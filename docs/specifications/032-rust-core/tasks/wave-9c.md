# Wave 9c: `squeal checks`, `squeal ci`, Folded `018-75`, and Closing Wave 9 Parity Gaps

Spec: `docs/specifications/032-rust-core/spec.md` (D1, D3, D6, D7, D8, D9, D12 Wave 9, D13, D15), `docs/specifications/032-rust-core/status.md`.
Board rows: `032-288` (closes `032-56`, `032-256`), `032-289` (closes `032-24`, `032-25`, `032-26`), `032-290` (folded `018-75` + CLI `ci` wiring + removing all 5 Wave 9 `KNOWN` gaps in `test/contracts/binary-gaps.ts`).

## Goals and Hard Invariants

1. **Zero TypeScript `src/` or `plugins/*/dist/` edits** (D3, D13, and human scope decision of 2026-12-14 23:10 CET from task `152e8132` for `018-75`). The ONLY TypeScript file edited in Wave 9c is `test/contracts/binary-gaps.ts` (removing the 5 Wave 9 `KNOWN` Rust entries once the Rust binary passes all 5 cases byte-for-byte).
2. **Zero live user store writes before Wave 12 cutover** (spec 032 Non-goals): `squeal checks` opens `store.sqlite` strictly read-only (`squeal-store`), `squeal ci export` uses a temporary scratch store of its own (deleted on exit) or in-memory keying, and `squeal-ci::transfer` tests operate strictly on disposable scratch stores.
3. **Zero new external crates in `Cargo.lock`:** `squeal-ci` reuses already-locked `miniz_oxide`, `rusqlite`, `squeal-exec`, `squeal-hosts`, `squeal-json`, `squeal-keys`, `squeal-policy`, `squeal-store`, `squeal-wire`, and `squeal-worktree`, keeping `squeal-cli` free of `tree-sitter` and `squeal-daemon`.
4. **Consolidated test binaries:** 1 integration test binary in `squeal-ci` (`rust/crates/squeal-ci/tests/ci.rs`) and existing 1 integration test binary in `squeal-cli` (`rust/crates/squeal-cli/tests/cli.rs`). Never add a new top-level `tests/*.rs` binary.
5. **Zero `unsafe`**, Rust files <= ~300 lines, path lists sent to `git` on stdin or bounded within `PATHSPEC_LIMIT` (100 paths & 16 KiB UTF-8+1), never unbounded argv.
6. **Oracle & symlinked `TMPDIR` verification:** Verify every command and contract against live TypeScript (`cli.parity.test.ts` with `SQUEAL_BIN`, `test/contracts/ci/ci.jsonl`) on both Node 26 and Node 22.19.0 and under a symlinked `TMPDIR` (matching macOS `/var -> /private/var`).

## Rows and Disjoint Ownership

### Sub-batch 1 (2 parallel Codex `gpt-6.3-astra` `high` workers)

1. **`032-288`: `squeal checks` in `squeal-cli` (closes `032-56` and `032-256`)**
   - **Owned files:** `rust/crates/squeal-cli/src/checks/**` and `rust/crates/squeal-cli/tests/checks/**`.
   - **Reference TS:** `src/cli/checks.ts`, `src/cli/checks-config.ts`, `src/cli/checks-text.ts`, `src/cli/container-blocked.ts`, `src/cli/setup/lint.ts` (`detectLint`), `src/runners/descriptions.ts` (`runnerCoverage`), `src/harness/shared/not-covered.ts` (`notCovered`), `src/cli/status-command.ts`, `test/contracts/cli/checks-cases.ts`, `test/cli/checks*.test.ts`.
   - **Key requirements:**
     - Read-only, zero daemon, zero writes: `squeal checks` exits 0 inside a git worktree, 1 outside a git worktree, 2 on any extra argument (`squeal checks: unknown argument "<arg>"\nUsage: squeal checks\n`).
     - Reproduces `checksText` byte-for-byte: config problems block (`checks-config.ts`: rejected-only, mixed rejected + accepted, rejected `runner: "jest"` hint pointing to top-level `jest` list, unparsed/malformed config), effective checks in config order + default `tests`/`slow`/`lint` blocks, store counts (`Test files now`, `Last result at revision N`, excluding unlisted container projects), `detectLint` installed/missing tool notes (pure file reads, no linter load), container consent readiness via `squeal-hosts::container::consent` (no `docker` spawn), quality gate fact when coverage or complexity is off, and `notCovered` tail.
     - Verify byte-for-byte parity on all 3 CLI contract cases (`checks-rejected-only`, `checks-rejected-mixed`, `checks-rejected-jest`) AND `test/cli/checks*.test.ts` scenarios against bundled/live TypeScript.

2. **`032-289`: `squeal-ci` core (`032-24`, `032-25`, `032-26`, `record`, `export`, `publish`, `proof`, `select`)**
   - **Owned files:** `rust/crates/squeal-ci/src/{codec,git_names,withheld,endpoints,parts,export,record,proof,publish,select}/**` and `rust/crates/squeal-ci/tests/ci/{contracts,export,record,proof,publish,select}.rs`.
   - **Reference TS:** `src/core/ci/`, `src/cli/ci*.ts`, `src/core/scheduler/rewritten-reads.ts`, `src/core/fs/git-names.ts`, `test/contracts/ci/{README.md,ci.jsonl,git-names-cases.ts,end-child-cases.ts,withheld-cases.ts}`, `test/contracts/cli/ci-cases.ts`.
   - **Key requirements:**
     - **Gzip codec (`codec/`):** RFC 1952 gzip encode/decode over `miniz_oxide` (CRC32 + ISIZE + strict EOF), bidirectionally verified against Node `zlib.gzipSync`/`gunzipSync`.
     - **`032-24` (`git_names/`):** Port `trackedRewrites` and `listingsBelowHere` with `PATHSPEC_LIMIT` (100 paths & 16 KiB UTF-8+1) and raw-byte git `-z` matching; pass all 7 `git-names` vectors in `test/contracts/ci/ci.jsonl` (including Linux non-UTF-8 hex filenames `bad-<ff>.txt` vs `bad-\uFFFD.txt`).
     - **`032-25` (`endpoints/`):** Port `endpoints-child` server + `hashInChild` parent (spawning child in its own process group, settling ONCE on start failure with no EPIPE double-rejection or uncaught error, tearing down the child process group on error/abort); pass the `end-child-start` contract in `test/contracts/ci/ci.jsonl`.
     - **`032-26` (`withheld/`, `parts/`):** Port `readRecorded`, `withheldOf`, `shownName`, `withheldLine`, `withheldLines`, `countsText`, `nothingText`, `readPart`, `readPartsIn`, `writePart` (`squeal-ci-part/3..6`); pass all 14 `withheld-record` and all 6 `withheld-export` vectors in `test/contracts/ci/ci.jsonl`.
     - **`export/`:** Full `ci export` (`parseExport`, `readPartsIn`, `partsRefusal`, `certifier`, runner-host Vitest / `node:test` keying via `squeal-wire` + `squeal-keys`, `bundleOf`, gzipped `results.json.gz`, `--carry`/`--select`/`--with-input-hashes`, exact stdout counts line & stderr per-file/withheld lines, exit 0/1/2) matching `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` byte-for-byte!
     - **`record/`, `proof/`, `publish/`, `select/`:** Clean native ports of `ci record` (preloading existing `ci-runtime` hooks, endpoint hashing child, writing `squeal-part-*.json`, always exiting with the wrapped command's code), `ci proof` (tree-equivalence + `--ignore` + `--export` guard + `--json` + `--github-output` + `--exit-code`), `ci publish` (push `<shared.ref>/<sha>` + prune beyond `--keep` & orphan refs > 24h + PR refusal), and `ci select` (selecting test files from prior exports, sharding, `--format json|list|args`, `-z`, `--relative-to-cwd`, `--github-output`).

### Sub-batch 2 (1 Codex `gpt-6.3-astra` `high` worker after Sub-batch 1 integrates)

3. **`032-290`: Folded `018-75` `.git` worktree-kind re-keying (`squeal-ci::transfer`), `squeal-cli` `ci` wiring, and removing all 5 Wave 9 `KNOWN` gaps**
   - **Owned files:** `rust/crates/squeal-ci/src/transfer/**`, `rust/crates/squeal-ci/tests/ci/transfer.rs`, `rust/crates/squeal-cli/src/ci/**`, `rust/crates/squeal-cli/tests/ci/**`, and `test/contracts/binary-gaps.ts` (ONLY removing lines 59-81).
   - **Reference TS & human scope decision (2026-12-14 23:10 CET, task `152e8132`):**
     - `src/core/store/transfer-{bundle,import,lists,rekey,rekeys,rows}.ts`, `src/core/shared/rekey-here.ts`, `docs/specifications/018-ci-and-shared-results/research/issue-261-server-keys.md` recommendation 1, and GitHub PR #368 (`w8Z/git-entry-rekey`).
     - **Folded `018-75` scope (Rust ONLY, zero TypeScript `src/` edits):**
       - When re-keying and proving CI imports whose input list includes `.git`, encode `.git` using the importing worktree's kind (`file` in a linked worktree -> `sha1(".git file")`, `directory` in a checkout -> `sha1(".git directory")`, absent -> `None`) rather than reading `.git` from the commit tree.
       - Accept exported keys whose input list includes `.git` when reproducible under `.git` as `file`, `directory`, or `absent` (leaving all other keys unchanged).
       - Prove in scratch-store integration tests that linked-worktree import from a checkout export goes current with zero reruns, absent-`.git` export imports into a checkout, and unreproducible `.git` keys (`"0".repeat(40)`) stay `refused: "unproven"`.
     - Wire `squeal ci <record|export|publish|proof|select|endpoints-child>` in `rust/crates/squeal-cli/src/ci/mod.rs`.
     - Remove all 5 Wave 9 `KNOWN` entries in `test/contracts/binary-gaps.ts` (`cli/ci-export-withheld-shard`, `cli/ci-export-withheld-all`, `cli/checks-rejected-only`, `cli/checks-rejected-mixed`, `cli/checks-rejected-jest`) and verify ALL `test/contracts/cli/cli.parity.test.ts` cases pass with `SQUEAL_BIN=rust/target/debug/squeal` on BOTH Node 26 and Node 22.19.0!
