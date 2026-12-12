# squeal-code: notes (row 032-07, 2026-12-11)

Pathless `squeal code` (`code`, `--json`, `--changed`, `--told`) in Rust, at parity with `src/cli/code.ts` and `src/cli/code-report.ts`. The parity cases are `test/contracts/cli/cases.ts` (46 cases); the CI leg is the `parity` job in `.github/workflows/rust-parity.yml`, apart from `rust.yml`. It runs on changes to `rust/`, `src/`, `test/`, `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `vitest.config.ts` and the workflow itself (review wave 2, N1).

## Where things are

- `squeal-policy`: `squeal.config.json` read through `squeal-json`; only the keys `code` reads (`complexity.enabled`, `complexity.threshold`, `complexity.maxFileBytes`, `coverage.enabled`), each falling back to its default on its own when missing or invalid. Row 032-11 adds the full validator behind `read_policy`.
- `squeal-store/src/repos/`: main-store readers (worktree record and liveness, consumers, revisions, registered consumers per `revision-registered:<id>`, the shell's wait consumer from the harness session variables).
- `squeal-code`: code-store reads (`store.rs`), `codeSince` and `toldTo` (`since.rs`), told and uncountable files (`told.rs`), the report (`report.rs`, `coverage.rs`), JSON (`json.rs`), text (`text.rs`, `words.rs`), collation (`collate.rs`).
- `squeal-cli/src/code.rs`: argument parsing, the unavailable messages, printing and exit codes.

## Collation

TypeScript sorts with `localeCompare` and no locale, so the order follows the default locale ICU reads from the environment. `Collation::from_env` reads it as ICU does on POSIX (the first of `LC_ALL`, `LC_MESSAGES`, `LANG` that is set, even when empty; encoding and modifier dropped; empty is `und`, `C`, `POSIX` or none set is `en-US`, both the root order) and builds an ICU4X `icu_collator` 2.4.1 collator with its compiled CLDR data.

Corpus: `test/contracts/cli/collation.ts` makes 1,200 distinct path-like strings (59 chosen edge cases plus seeded generated paths: mixed case, digits, `/`, `_`, `-`, `.`, spaces, Polish, German, Nordic, French, Cyrillic, Greek, Japanese, an emoji, a combining accent, a NUL and a tab) and writes them in `Intl.Collator(locale).compare` order to `collation-en-US.txt` and `collation-pl-PL.txt` (8 ties in each). `collation.test.ts` regenerates both and fails on drift; `tests/collation.rs` checks every adjacent pair's sign with the Rust collator and that sorting the reversed list gives the file's order.

Result: Node 26.13.0 and Node 22.19.0 give identical files; the Rust collator agrees on all 1,199 pairs in both locales. Checked that the test discriminates: the root collator on the `pl-PL` file gets 11 of 1,199 pairs wrong. Earlier probe: `pl_PL`, `de_DE`, `sv_SE`, `cs_CZ` and `C.UTF-8` from the environment matched Node's `localeCompare` under the same `LANG`.

`Collation::compare_utf16` compares JavaScript strings as code units (review wave-3c B2, for `squeal-status`'s text). Node's ICU sorts a lone surrogate as an unassigned code point of its own value: after U+D7FF and before the private use area, which sorts the same way, and long before U+FFFD. ICU4X's `compare_utf16` reads it as U+FFFD (`"\ud800z"` after `"\ufffda"`, Node before). So the lone surrogates of the two strings are renamed, in their order, onto U+E000 and up, and each private-use character moves up by as many. It agrees with Node 26.13's `localeCompare` on all 576 ordered pairs of 24 strings (lone surrogates of both halves, U+D7FF, private use, U+F8FF and U+F900, U+FFFD, a pair). It is not Node's order only when a string holds one of the last private-use code points before U+F900 (as many as the distinct lone surrogates) beside a lone surrogate.

**Accepted exception** (the human, 2026-12-12, after `reviews/wave-3c-r2.md` B2): this residual stays. Such strings can sort in the opposite order to Node's: `"\uf8fe\ud800z"` and `"\uf8ff\ud800a"` come out reversed in `squeal status --full`. The clamp at U+F8FF merges distinct private-use characters. Both strings must hold a lone surrogate beside one of the last private-use code points before U+F900. An exact comparison would rewrite part of ICU's ordering for lone surrogates. Revisit it if real data ever shows such names.

### The locale rule (review wave 2, B1)

A variable that is set but empty does not fall through: it is the root locale `und`. The candidate took the first non-empty one, so `LC_ALL=` with `LANG=pl_PL.UTF-8` sorted Polish in Rust and root in TypeScript. Node's answer, `env -i PATH=/usr/bin:/bin <vars> node -e` printing `new Intl.Collator().resolvedOptions().locale` and `["ś","ss"].sort((a,b)=>a.localeCompare(b))`; Node 26.13.0 and 22.19.0 print the same on every row:

| Environment | Locale | Order |
|---|---|---|
| none set | `en-US` | `ś,ss` |
| `LANG=pl_PL.UTF-8` | `pl-PL` | `ss,ś` |
| `LC_ALL=` `LANG=pl_PL.UTF-8` | `und` | `ś,ss` |
| `LC_MESSAGES=` `LANG=pl_PL.UTF-8` | `und` | `ś,ss` |
| `LC_ALL=` `LC_MESSAGES=pl_PL.UTF-8` | `und` | `ś,ss` |
| `LANG=` | `und` | `ś,ss` |
| `LC_ALL=pl_PL.UTF-8` | `pl-PL` | `ss,ś` |
| `LC_ALL=pl_PL` `LANG=en_US.UTF-8` | `pl-PL` | `ss,ś` |
| `LC_MESSAGES=pl_PL.UTF-8` | `pl-PL` | `ss,ś` |
| `LC_MESSAGES=pl_PL.UTF-8` `LC_ALL=en_US.UTF-8` | `en-US` | `ś,ss` |
| `LC_ALL=C`, `POSIX` or `C.UTF-8`, each with `LANG=pl_PL.UTF-8` | `en-US` | `ś,ss` |
| `LANG=C` | `en-US` | `ś,ss` |
| `LC_COLLATE=pl_PL.UTF-8`, `LC_CTYPE=pl_PL.UTF-8` or `LANGUAGE=pl_PL.UTF-8` alone | `en-US` | `ś,ss` |
| `LC_COLLATE=en_US.UTF-8` or `LC_COLLATE=` with `LANG=pl_PL.UTF-8` | `pl-PL` | `ss,ś` |
| `LC_ALL=pl_PL@euro` | `pl-PL-x-lvariant-euro` | `ss,ś` |
| `LC_ALL=zz_ZZ.UTF-8` | `zz-ZZ` | `ś,ss` |

So ICU reads `LC_ALL`, `LC_MESSAGES`, `LANG` in that order, takes the first set, and never reads `LC_COLLATE`, `LC_CTYPE` or `LANGUAGE`. Rust drops the modifier (`pl-PL` for `pl_PL@euro`) and orders this pair as Node does; no case pins a modifier beyond that. The parity cases `cli/code-locale-*` (text and `--json`: empty `LC_ALL`, empty `LC_MESSAGES`, Polish `LANG` alone) run TypeScript in a Node process of its own with that environment; the candidate's binary failed the four empty-variable cases.

## Release binary size (`cargo build --locked --release -p squeal-cli`, no profile changes)

| | bytes | stripped |
|---|---|---|
| before (HEAD 303c011086, `--version` only) | 451,744 | 341,584 |
| after (this row) | 4,642,240 | 4,188,080 |

Where the growth comes from, by a probe binary outside the repository: ICU4X's collator with root data only adds about 1.35 MB; reading the locale at run time (every locale's tailoring) adds about 35 KB more. The rest is bundled SQLite through `rusqlite` (already in `squeal-store`, first linked into the binary here) and this row's code.

## Smoke run on this repository's stores (2026-12-11, release binary vs the committed TypeScript bundle 0.1.802 via `test/contracts/cli/squeal-ts.sh`)

- This worktree (live daemon): `code` (8,627 bytes), `code --json` (23,943 bytes), and in this Claude Code session `code --changed` (205), `code --told` (65), `code --changed --json` (346), `code --told --json` (170): byte-identical, exit 0 on both sides.
- The main checkout (no daemon, recorded file hashes): `code --json` (23,115 bytes) byte-identical; `code` text identical after TypeScript's first line, the no-daemon notice, which is the known gap `cli/code-dead-daemon-hashes` (Wave 3).
- No field needed masking: pathless `code` prints no clock-derived value except inside that notice.

## Known gaps (`test/contracts/binary-gaps.ts`, rust)

- `cli/status-json`: `status` is row 032-08.
- `cli/code-code-store-older`: TypeScript migrates an older `code.sqlite` and answers; Rust reads without migrating and prints "The code store cannot be read." (D8, until cutover). The binary runs first in the parity test so it sees the unmigrated store.
- `cli/code-dead-daemon-hashes`: the no-daemon notice runs `git status`; Rust prints every other line (D10, Wave 3). `cli/code-dead-daemon` (no recorded hashes, no notice) passes.

## Not in this build (exit 2, "not in this build (spec 032 D10, Slice 1a)")

`code <paths>`, `code --base`, and `code --help`/`-h` (usage text with paths is Slice 1b's). Every other command prints "squeal: this build answers only --version and pathless code (spec 032 D10)" and exits 2.

## Malformed rows: where Rust only approximates TypeScript

The cases cover what Squeal writes. Where TypeScript would throw on a hand-damaged row, Rust returns a decode error, which prints "The code store cannot be read." (exit 1); TypeScript throws out of the command instead. Untested on purpose:

- code meta `uncountable:<worktree>` holding JSON `null` (TypeScript: `Object.entries(null)` throws); an array there is read by index keys, as `Object.entries` does; any other non-object is empty.
- a coverage file's `runners` that is not an array (TypeScript's `.map` throws); a non-string runner name is printed through `String(value)`.
- a count without `range` (TypeScript reads `fn.range.startLine` and throws).
- column type mismatches fail as `src/core/store/codec.ts` does, but the message is Rust's.

## Decisions the brief did not settle

- `statusCommand` (the command a session's harness prints) is not ported: pathless `code` prints it only in the no-daemon notice, which is the Wave 3 gap. Coverage lines use the literal `squeal`, and the per-function CRAP reasons that carry the command are read only with paths (`coverageByFunction` gets no paths). So the session cases exercise `waitConsumer` (whose changes `--changed` and `--told` report) rather than the command name.
- `waitForPass` (TypeScript re-reads while a live daemon has `pending` files) is not ported: a file is `pending` only with paths, so a pathless report never waits.
- Session variables: the cases cover Claude Code, Codex and Antigravity; Pi and OpenCode reach the wait consumer only from a bundle path (`PLUGIN_DATA`, `PLUGIN_ROOT`) or with both OpenCode ids, and the harness unsets all of them on both sides.
- `squeal-code` depends on `rusqlite` directly (same version and features as `squeal-store`) for the joined reads `Snapshot::select` does not cover. No change was needed in `squeal-store/Cargo.toml`, `squeal-keys` or `squeal-json`.
