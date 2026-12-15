# Wave 9b: Native `tree-sitter` Complexity, Bounded Keeper Listings (`032-27`), and `lint`

Spec: `docs/specifications/032-rust-core/spec.md` (D1, D3, D8, D9, D12 Wave 9, D15), `docs/specifications/032-rust-core/status.md`.
Board rows: `032-284`, `032-285` (closes `rust-parity` row `032-27`), `032-286`, `032-287`.

## Goals and Hard Invariants

1. **Zero TypeScript `src/` or `plugins/*/dist/` edits** (D3, D13).
2. **Zero live user store writes before Wave 12 cutover** (spec 032 Non-goals): every `code.sqlite` and `lint.sqlite` writer operates strictly on scratch/test directories (`tempfile::TempDir` or explicit scratch paths), preserving the exact `user_version = 1` schemas (`src/core/code/store/schema.ts`, `src/core/lint/store/schema.ts`, `test/contracts/store/schema.sql`) with zero schema bump and all additive tables/indexes.
3. **Keep `squeal-cli` lean:** `squeal-code-pass` and `squeal-lint` are separate workspace crates and do not add `tree-sitter-typescript` to `squeal-cli`.
4. **Consolidated test binaries:** 1 integration test binary per crate (`rust/crates/squeal-code-pass/tests/code_pass.rs` and `rust/crates/squeal-lint/tests/lint.rs`). Never add a new top-level `tests/*.rs` file per row.
5. **`u32`-interned path tables** in pass/in-memory state; **no SQLite transactions held across external waits** (child process spawns, git calls, or ESLint/oxlint execution); **zero `unsafe`**; Rust source files <= ~300 lines; `~/.cargo/bin/cargo --locked -j 2`.
6. **Oracle verification before completion:** Workers must run targeted parity comparisons against the live TypeScript implementation (`node --import tsx`) on real fixtures and tricky edge cases, and verify under a symlinked `TMPDIR` (matching macOS `/var -> /private/var`).

## Rows and Disjoint Ownership

### Sub-batch 1 (3 parallel Codex `gpt-6.3-astra` `high` workers)

1. **`032-284`: Native `tree-sitter` complexity counter, `code.sqlite` v1 store, pass, and CRAP**
   - **Owned files:** `rust/crates/squeal-code-pass/src/{count,store,pass,crap}/` and `rust/crates/squeal-code-pass/tests/code_pass/{count,store,pass,crap}.rs`.
   - **Reference TS:** `src/core/code/count/` (`index.ts`, `parser.ts`, `typescript.ts`, `python.ts`, `walk.ts`, `README.md`), `src/core/code/store/`, `src/core/code/pass/`, `src/core/code/crap/`.
   - **Key requirements:**
     - Use native `tree-sitter 0.25.10` with `tree-sitter-typescript 0.23.2` (`LANGUAGE_TSX` for `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.mts`, `.cts`) and `tree-sitter-python 0.25.0` (`LANGUAGE` for `.py`), `COUNTER_VERSION = 6`.
     - Implement **all 5 `0.23.2` grammar-gap rewrites** from `src/core/code/count/README.md` and `parser.ts` (`export type * from` / `export type * as N from`, raw NUL -> space for TS/JS only while keeping NUL in Python, `import("x")` in type contexts via iterative underscore replacement, tagged-template invalid `\x`/`\u` escapes via `\_`, and the 7 type keywords after `<` via iterative underscore replacement).
     - **CRITICAL UTF-16 parity trap:** `web-tree-sitter` uses UTF-16 code units for `startIndex`/`endIndex` and `startPosition.column`/`endPosition.column`, and `parser.ts` preserves UTF-16 lengths when rewriting `import("...")` (including non-ASCII/astral characters inside quotes). Parse with `tree_sitter::Parser::parse_utf16` (or exact UTF-16 offset/column projection) so every `startLine`, `startColumn`, `endLine`, `endColumn` (1-based, UTF-16 columns), `qualifiedName`, `occurrence`, `bodyHash` (via `squeal_keys::text_hash::line_hash`), `complexity`, `decisions`, and `errors` matches TypeScript `countFile()` identically on ASCII, BMP non-ASCII, and astral surrogate-pair inputs.
     - Exact `code.sqlite` v1 store (`meta`, `counts`, `files`, `checks`, `states`, `transitions`, `views`, `coverage`, additive `coverage_parts`, additive `CODE_INDEXES`, `user_version = 1`, `STRICT` / `WITHOUT ROWID`, exact pragmas, prune, read-back verified by `squeal-code`!).
     - Incremental complexity pass with `u32`-interned paths (`counts`, `files`, `checks`, `states`, `transitions`, `too_big`, `edited_revision`/`edited_at`, retry/uncountable budget) and CRAP score computation + coverage join (`crap::score`, thresholds, transitions). Per the D14/D15 decision recorded in `status.md` (Wave 9b B4), Node 26 / standard IEEE-754 `f64::powf(3.0)` governs newly judged CRAP scores (`score(36.0, 1.0 / 6.0) == 786.0000000000001`, `FAIL` at threshold `786.0`), prior Node 22 stored states stay until rejudged and transition once at cutover, and `tests/code_pass/crap.rs` pins the exact bit-level value and verdict across all CI target platforms without epsilon masking.
     - Oracle test: run `countFile()` via `node --import tsx` on a rich corpus (TS, TSX, JS, Python, all 5 grammar gaps, non-ASCII/astral/NUL, classes/lambdas/match-case/except*/assert, parse errors) and confirm 100% agreement on every field.

2. **`032-285`: Bounded `listing-pathspecs` keeper checks (closes `032-27`)**
   - **Owned files:** `rust/crates/squeal-code-pass/src/listings/` and `rust/crates/squeal-code-pass/tests/code_pass/listings.rs`.
   - **Reference TS:** `src/core/fs/command-line.ts`, `src/core/fs/git-names.ts`, `src/core/watcher/linked-files.ts`, `src/core/run-evidence/listings.ts`, `test/contracts/path-bounds/path-bounds.jsonl`, `test/run-evidence/listing-moves-many.test.ts`.
   - **Key requirements:**
     - Port `COMMAND_LINE_PATH_BYTES` (16,384), `PATHSPEC_LIMIT` (100 paths & 16 KiB, each path's UTF-8 bytes + 1), `fits_pathspecs`, `byte_name`, `byte_names`, `decoded_name`, `text_name`, `names_below`, `linked_files`, `listings_among`, `files_below`, `listing_directories`, `listing_pathspecs`, `listing_moves`, and `changed_during`.
     - Load and assert **all 5 `listing-pathspecs` contract vectors** in `test/contracts/path-bounds/path-bounds.jsonl` (`few`, `100 directories`, `101 directories`, `16 KiB exactly`, `16 KiB plus one byte`).
     - Match git's `-z` output by raw bytes before UTF-8 decoding (`bad-<ff>.txt` vs `bad-\u{FFFD}.txt` never conflated regardless of whether pathspecs fit or overflow onto whole-worktree listing).
     - Real git repo integration tests for `listing_moves`: below and above the 100-directory and 16 KiB bounds, tracked + untracked + deleted files, ignored files, untracked paths outside asked listings, gitlinks (`160000`) / nested repos excluded, symlinks (`120000`) to directories followed through `linked_files`, and symlinked `TMPDIR`.

3. **`032-286`: Lint core, `lint.sqlite` v1 store, surface formatting, and native `oxlint` provider**
   - **Owned files:** `rust/crates/squeal-lint/src/{core,store,surface,provider/oxlint}/` and `rust/crates/squeal-lint/tests/lint/{core,store,surface,oxlint}.rs`.
   - **Reference TS:** `src/core/lint/{eslint,fingerprint,transition}.ts`, `src/core/lint/store/`, `src/core/lint/surface/`, `src/core/lint/provider/oxlint/`, `src/core/lint/pass/provider.ts` (shared provider types).
   - **Key requirements:**
     - Exact `eslint_findings`, `line_hash`, `LINE_TEMPLATES` (`react-hooks/exhaustive-deps`), `finding_message`, `lint_fingerprint` (delegating to `squeal-keys` where identical), `lint_transition`, and `match_findings`.
     - Exact `lint.sqlite` v1 store (`meta`, `checks`, `results`, `states`, `transitions`, `views`, additive `views_by_check` index, `user_version = 1`, `STRICT` / `WITHOUT ROWID`, exact pragmas, prune, read-back verified by `squeal-store` / `squeal-sections`!).
     - Surface formatting & delivery (`lint_entry_line`, `lint_summary_line`, `lint_failed_line`, `lint_off_line`, `lint_lines`, `lint_registration_line`, `lint_status_lines`, `cpu_wait_words`, news/report/snapshot/told helpers) matching TS `test/lint/surface/` fixtures byte-for-byte.
     - Native `oxlint` provider (`OXLINT_PROVIDER_VERSION = 1`, `discover`, `configs`/`config_set`, `cache` in `lint.sqlite` meta/shared connection, `output` JSON parsing, `run`/`spawn` with bounded guard + timeout retry-once + 3-failures-in-10-min off rule excluding timeouts, `VP_VERSION` off rule, `above` root config check, disk-blob verification after run, `LintProvider` trait/types shared cleanly with `032-287`).
     - Test against real `node_modules/.bin/oxlint` (or repo `oxlint` install) on scratch projects plus unit tests for timeout, config changes, ignores, and failure-window behavior.

### Sub-batch 2 (1 Codex `gpt-6.3-astra` `high` worker after Sub-batch 1 integrates)

4. **`032-287`: Native lint pass orchestration and ESLint Node worker-host bridge**
   - **Owned files:** `rust/crates/squeal-lint/src/{pass,provider/eslint}/` and `rust/crates/squeal-lint/tests/lint/{pass,eslint}.rs`.
   - **Reference TS:** `src/core/lint/pass/`, `src/core/lint/provider/{protocol,thread,eslint-provider,script}.ts`, `plugins/claude-code/dist/cli/lint-worker.mjs`.
   - **Key requirements:**
     - ESLint Node worker-host bridge (`provider/eslint/`): spawns Node running a small inline ESM `worker_threads` bridge that loads the existing `lint-worker.mjs` (or `worker.js`) with `workerData: { root, format }` and forwards `ToWorker`/`FromWorker` (`open`, `refresh`, `inputs`, `lint`, `progress`, `building`, `done`, `error`) as newline-delimited JSON over a dedicated private Unix domain socket (mode-0700 temp directory with child stdout/stderr nulled so plugin writes to fd 1/2 never touch protocol frames, zero edits to TypeScript `src/` or `plugins/*/dist/`).
     - Enforces `guardMs` per step, `startMs` while `building`, process-group termination on timeout/close/drop (never leaving orphan Node/worker processes), 3-failures-in-10-min off rule (timeouts excluded, matching `ThreadTimeout` / row `017-41`), and `EslintProvider` delta accumulation (`held`, `walked`, `lookups`, `moved`, `PROVIDER_VERSION = 6`).
     - Native `pass/` orchestration (`keys` using `squeal_keys::lint`, `unlisted`, `judge`, `commit_entry`, `records`, `state`, `rekey`, `held`, `moment`, `run`, `session`, `LintPass` with `u32`-interned path table, no SQLite transactions held across external provider calls, tool retirement when removed from `lint.tools`, config-change summary vs edit transitions, timeout retry-once).
     - End-to-end integration tests running real ESLint through `plugins/claude-code/dist/cli/lint-worker.mjs` (and verifying `lint.sqlite` written by Rust reads cleanly via `squeal-store` and matches TS `lint` keys/findings/transitions) plus end-to-end `oxlint` pass test.
