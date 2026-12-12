# Golden status detail and configuration lines (spec 032, row 032-21)

`detail.jsonl` holds what the TypeScript renderers of text `status`'s detail and configuration lines give for built inputs. `rust/crates/squeal-text` must reproduce every `output`: `cargo test -p squeal-text` reads it (`tests/detail.rs`). `status-detail.test.ts` regenerates the file and fails on any difference. After a deliberate change, rewrite it:

```sh
LC_ALL=C pnpm exec tsx test/contracts/status-detail/generate.ts --write
```

Line 1 is the header, `{"contract":"status-detail","kinds"}`. Every other line is `{"kind","name","input","collation"?,"output"}`. The Rust test fails on a kind it does not know.

## Inputs and outputs

- Each `input` holds the function's arguments by name, as plain JSON in the snapshot's shapes. A snapshot argument (`s`) is `snapshot.ts`' `BASE` with the case's parts over it, so it holds every field the Rust views require; a header or a part holds only what its function reads.
- Numbers JSON has no form for are written `{"$num":"NaN"}`, as in `test/contracts/status-text/` (`case.ts`, `stringify`). Strings keep lone surrogates.
- `output` is the function's value, or `{"throws":"RangeError: Invalid time value"}` where TypeScript throws (`toISOString` of a time out of range); Rust returns `InvalidTime` there.
- `collation`, on a case whose daemon notes name two or more command lines: `[a, b, sign]` of `Math.sign(a.localeCompare(b))` for each ordered pair. `foldedText` sorts by it. The Rust test answers the injected `Collate` from this list and fails on any other pair, so `cargo test` needs no ICU. The generator runs with `LC_ALL=C`, ICU's `en-US`, which collates as the root.
- No case reads a local clock: these lines print instants with `toISOString`, in UTC.

## Kinds

| Kind | TypeScript (`src/core/status/` unless named) | Rust (`squeal_text::detail::`) | Cases |
| --- | --- | --- | --- |
| `countedText`, `partsSuffix`, `failureCountText` | `checks.ts` | `checks::*` | 7, 4, 4: zero, no file level, a word, `NaN`, `-0`, each check kind |
| `splitByValidity`, `knownFailureCounts`, `earlierFailuresLines` | `checks.ts` | `checks::*` | 1, 2, 4 |
| `notCurrentText` | `checks.ts` | `checks::not_current_text` | 17: not listed (starting, dormant, a lease), all current, live or not, a late feed, an install, the runner part, dormant and listed, phases and on-request, tests apart from files |
| `fullSuiteText` | `fullSuiteText` (`state/header.ts`) | `full_suite::full_suite_text` | 5 |
| `revisionText`, `statusRevisionText`, `worktreeLine`, `shortCommit` | `revisionText` (`state/revision-commit.ts`), `identity.ts` | `identity::*` | 4, 7, 11, 4: moved `HEAD`, dirty and not known, each down reason, no commit |
| `remoteLines`, `unlistedText`, `containerLines` | `remote-status.ts`, `container-status.ts` | `remote::*` | 3, 12, 2: the lease-wait pattern's edges (empty, two lines, a tab, a no-break space, no first word, lone surrogates) |
| `commitLines`, `commitHiddenParts` | `commit-lines.ts` | `commit::*` | 6, 5: deleted, more paths, unanswered paths with and without more |
| `importLines`, `importDefaultLines` | `import-lines.ts` | `imports::*` | 4, 11: every reason, Node said by the shared line, only Node |
| `nodeMismatchLines`, `squealMismatchLines` | `node-mismatch.ts`, `squeal-mismatch.ts` | `shared::*` | 11, 4: every pin state |
| `codeStatusLines`, `coverageStatusLines` | `code-status.ts` | `code::*` | 10, 13: counting, uncountable, every wait and cause, each check set |
| `lintStatusPart` | `lint-status.ts`, `lintStatusLines` (`lint/surface/format.ts`) | `lint::lint_status_part` | 13: off, unreadable, every part, CPU waits, a `NaN` and a negative not-linted count, whitespace trimming |
| `ignoredConfigLines`, `configProblemsLine` | `ignored-config.ts`, `config-problems.ts` | `config::*` | 5, 5 |
| `unknownFilesLines`, `unknownFileText` | `unknown-files.ts` | `unknown_files::*` | 4, 5: a reason cut at 300 units inside a pair |
| `runtimeFilesLines` | `runtime-files.ts` | `runtime::runtime_files_lines` | 4: ids that collide only through their NUL separator |
| `detailLines`, `hiddenParts` | `status-detail.ts` | `block::*` | 24, 4: every daemon line, folded and exit notes, `--notes`, invalid times |

## Left to later rows

- `formatStatus` itself, which orders these lines with row 032-19's, and the CLI are row 032-22's. It wires `squeal_code::Collation::from_env` as the `Collate` and passes this runtime's version as `own`.
- The daemon texts the block calls (`ageText`, `stoppingText`, `deathText` and the rest) are row 032-19's, golden in `test/contracts/status-work/`.
