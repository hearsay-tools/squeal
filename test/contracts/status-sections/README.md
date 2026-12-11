# Golden store sections of the status snapshot (spec 032, row 032-14)

Three files hold what the TypeScript section functions give over fixed stores. `rust/crates/squeal-sections` must reproduce every `output`: `cargo test -p squeal-sections` reads `sections.jsonl` (`tests/sections.rs`), `imports.jsonl` (`tests/imports.rs`) and `lint.jsonl` (`tests/lint.rs`). `sections.test.ts` regenerates each file and fails on any difference. After a deliberate change, rewrite them:

```sh
pnpm exec tsx test/contracts/status-sections/generate.ts --write                 # all three
pnpm exec tsx test/contracts/status-sections/generate.ts --write --only sections # one group
```

Line 1 is the header: `{"contract":"status-sections","group","kinds"}`. Every other line is `{"kind","name","input","output"}`. The Rust tests fail on a kind they do not know.

## Inputs

- `input.stores`: the case's stores as rows, in the store contract's row format (`test/contracts/store/README.md`): `store.sqlite`, and `code.sqlite` or `lint.sqlite` where the case has one. A side store is `"missing"`, `"older"` (an empty file at `user_version` 0) or `"newer"` (`user_version` 99 with a `meta` table) in place of its rows. The Rust test loads the rows into `test/contracts/store/schema.sql` and opens the stores through `squeal_store::read`.
- `input.worktreeId`: always `0123456789abcdef`, rooted at `/home/user/project`. The paths are fixed text, never this machine's.
- Facts other rows own are recorded as plain input. The Rust crate takes them as the plain types in `src/inputs.rs`: the header (row 032-13), the daemon's liveness (row 032-12), the policy keys a section reads (row 032-11), the worktree's test states and each keyed file's claimant (row 032-13).
- `input.rustOutput`, where present: what Rust gives where it differs from TypeScript by design. The only case is an older code or lint store. TypeScript migrates it in place; Rust never migrates a code or lint store (spec 032 D8). The Rust tests compare against `rustOutput` in place of `output` there.

## Sections

| Kind | TypeScript function | Rust | Cases |
| --- | --- | --- | --- |
| `notes` | built inline in `snapshot()` (`snapshot.ts`), with `recoveryNote` | `notes::notes` | 15: not registered, no revision, every recovered-store mark (finders, cut short, not JSON, JSON null, a number, a time no `Date` holds, a prototype-member finder, a lone surrogate) |
| `daemonNotes` | `readStatusDaemonNotes` (`remote-status.ts`) | `daemon_notes::daemon_notes` | 13: none, coloured, topics, newest twenty, malformed items, not an array, not JSON, every not-run reason, unknown and null reasons, legacy sentences, a legacy sentence with lone surrogates |
| `remote` | `remoteOf` (`remote-status.ts`) | `remote::remote_of` | 7: none, a pool without a summary, awake, dormant forms |
| `containers` | `containersOf` (`container-status.ts`) | `remote::containers_of` | 2: none, two containers |
| `listingFailed` | `listingFailedOf` (`remote-status.ts`) | `daemon_notes::listing_failed` | 9: this revision, an earlier one, listed, not in the header, a stopped daemon, a null reason, a legacy sentence, a note without a revision, none |
| `runtimeFiles` | `runtimeFilesStatus` (`runtime-files.ts`), spread as `snapshot()` does | `runtime::runtime_files` | 12: no rule, nothing applied, applied, rule changed, reader unverified, at another key, unlisted reader, no rule left, malformed records, lone surrogates in a rule (applied, and signed for other ones) |
| `unknownTestFiles` | `unknownTestFilesOf` (`unknown-files.ts`) | `unknown::unknown_test_files` | 11: none, each stored reason, unknown recorded causes, recorded texts and a key with lone surrogates, keyed after the listing, a refined revision that is not whole, dormant remote and stack (lease, no pool free), lookup-only, more than twenty sorted by `localeCompare` |
| `code` | `codeStatusOf` (`code-status.ts`) | `code::code_status`, over `squeal-code` | 18: complexity off, no common dir, store missing (zero block, `withoutCoverage`), newer, older (`rustOutput`), empty, counts and uncountable files, session and oldest registration, coverage on with and without a summary, checks off, lone surrogates in `notRead` and in unknown causes, an unreadable summary version, a null summary entry |
| `importsOf` | `importsOf` (`snapshot.ts`, `"newest"` detail) | `imports::imports_of` | 22: every reason a file is not current, `shared.ref` set, equal keys, pending keys, environment differences, re-keys, a header whose texts hold lone surrogates, earlier-release and unreadable headers |
| `squealMismatch` | `squealMismatchOf` (`squeal-mismatch.ts`) | `imports::squeal_mismatch_of` | 6: none, CI's format, another daemon's format, the same, unreadable, not JSON |
| `blockingDifferences` | `blockingDifferences` (`import-environment.ts`) | `imports::blocking_differences_of` | 4: projects that differ only in a lone surrogate, lone surrogates in every part, the same ones on both sides, no descriptor |
| `lintStatus` | `lintStatusOf` (`lint-status.ts`) | `lint::lint_status_of` | 21: policy off, store missing (with a registration), newer, older (`rustOutput`), empty, counts and reasons, progress, holds, a hold whose group holds a lone surrogate, CPU waits, went to fail by session and oldest, tool reasons, malformed records, a damaged state row |

Strings are JavaScript strings throughout (review B2 of wave 2b): the policy inputs, the descriptor parts and every text built from stored JSON keep lone surrogates, as `squeal_json::JsString`, and sort by UTF-16 code units. The Rust tests decode a string input as a `JsString` and fail on a non-string where TypeScript holds a string. Only SQLite TEXT is a Rust `String`: Node already wrote a lone surrogate there as U+FFFD.

Per-kind notes:

- `notes`: `snapshot()` builds the list inline, so the generator builds it the same way from the worktree row, the latest revision and the exported `recoveryNote`.
- `runtimeFiles`: input `policy` is `{ runtimeFiles, inputs }`. `inputs` is the policy object `runtimePolicySignature` hashes.
- `unknownTestFiles`: input `states` is `{ files, notable }` (`worktreeStatesOf`), `lookupOnly` is the baseline mode, and `claimants` maps `project\0path` to `claimantOf`'s answer at the pinned moment `NOW`. Rust takes the claimant as a closure. `localeCompare` is ICU root collation (`squeal_code::Collation::from_env(|_| None)` in the test).
- `code`: input `policy` holds the keys `codeStatusOf` reads, plus `fileSetsCrap` and `fileSetsUntested`, whether `squeal.config.json` itself sets them (`setWithoutCoverage` reads the file). `hasCommonDir: false` is a worktree with no common dir. `shell` is the asking session, or `null`.
- `importsOf`: input `sharedRef` is the policy's `shared.ref`. `output.fragment` is the fields `importsOf` gives, less `shared`. `output.imports` is the list `importsOf` hands `sharedOf`. The generator mirrors that list's rule from `importsOf`.
- `blockingDifferences`: input `exported` and `local` are the descriptors as the `environments` table stores them (`JSON.stringify`), or `null`. The status path reads an environment by its project's SQLite TEXT name, where a lone surrogate is already U+FFFD, so this kind compares descriptors that differ only in lone surrogates directly (review B2 of wave 2b).
- `lintStatus`: input `shell` is the asking session. CPU waits are written at `T0`, stale at any real moment, or at 7e12 ms, fresh at any real moment (see below).

## Exported for this contract

`recoveryNote` and `importsOf` in `src/core/status/snapshot.ts` gained `export`; nothing else in `src/` changed.

## Left to row 032-08

- Wiring the real inputs: the header, the daemon's liveness, the policy, the worktree's states and `claimantOf` come from rows 032-11 to 032-13. The collation comes from the environment (`Collation::from_env`).
- `shared`: `sharedOf` and its pinned-Node probe. `imports_of` hands it the list it reads.
- The worktree's common dir: the code block needs it to find `code.sqlite`. `commonDir` returning `null` is a case here; resolving it is 032-08's.
- Older code and lint stores: TypeScript migrates them and gives a block; Rust gives no code block and the lint block's unreadable message (`rustOutput`). Status from Rust differs there until a daemon migrates the store.
- The lint block reads `Date.now()` for CPU waits (`readCpuWait`). Rust takes `now_ms` as input; the test passes the real clock, and the cases sit far on either side of the freshness window so any real moment gives the same output.
- `imports.header` is missing from the store contract's row dump (`ENCODED` in `test/contracts/store/row-dump.ts`). `imports-fixture.ts` adds it at run time; the lasting fix is one line in `row-dump.ts`, which this row does not own.
- `squeal-code` keeps its coverage summary reader (`read_summary` in `coverage.rs`) private, so `code.rs` reads `coverage:<worktree>` itself. Exporting it from `squeal-code` would remove the copy.
