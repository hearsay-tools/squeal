# Wave 9a: Import graphs (`oxc_parser`, `oxc_resolver`, Python) and `squeal impact`

## Goal

Port the JS/TS import graph (`src/runners/js-graph/*`) using `oxc_parser` and `oxc_resolver`, the Python import graph (`src/runners/pytest/graph/*`) using `tree-sitter-python`, and `squeal impact` (plus its hidden deprecated alias `squeal reach`, porting `src/core/reach/*` and `src/cli/reach*.ts`) into the Rust core.

## Constraints

- Small, independently reviewable slice (3 rows: `032-281`, `032-282`, `032-283`).
- Preserve exact SQLite schemas (`store.sqlite`, `code.sqlite`) with zero schema bump and zero writes, checkpoints, or migrations.
- Use `u32`-interned path tables inside graph structures.
- Follow Spec 032 D9 (exact ECMAScript JSON formatting via `squeal-json`) and D15 (strict parity on machine JSON, exit codes, ordering, provenance, uncertainty, and CLI text).
- Keep consolidated integration test binaries (one `tests/graph.rs` in `squeal-graph`, one `tests/impact.rs` in `squeal-impact`, and existing `tests/cli.rs` in `squeal-cli`).
- Keep every Rust file <= ~300 lines, zero `unsafe` code, zero TS edits, zero live user store writes.

## Rows and disjoint ownership

- **032-281 (`squeal-graph::js`)**:
  - Owns: `rust/crates/squeal-graph/src/js/**`, `rust/crates/squeal-graph/tests/js/**`.
  - Ports `src/runners/js-graph/{parse,code-ranges,resolver,tsconfig,packages,loader-chain,preload-notes,glob,modules,closures,graph}.ts` using `oxc_parser` and `oxc_resolver`.
  - Covers static imports, re-exports, `require(...)`, `import(...)`, template-literal glob imports, computed-specifier incompleteness with file+line reasons, `package.json`/`tsconfig*.json` manifest tracking, absent candidates, `node_modules` exclusion, preloads, loader chains, `u32`-interned paths, `ClosureIndex`, `affected(changed)`, and incremental `invalidate(changed)`.
- **032-282 (`squeal-graph::python`)**:
  - Owns: `rust/crates/squeal-graph/src/python/**`, `rust/crates/squeal-graph/tests/python/**`.
  - Ports `src/runners/pytest/graph/{stdlib-names,parse,derive-roots,search-path,resolver,modules,closures,graph,index}.ts` using `tree-sitter-python`.
  - Covers `import`, `from ... import`, relative imports, `importlib.import_module` literals vs dynamic incompleteness, `pytest_plugins`, `derive_roots` from `pyproject.toml`/`setup.cfg`, `prepend`/`append`/`importlib` search paths, ancestor `conftest.py` and `__init__.py`, absent shadowing candidates, stdlib exclusion, `u32`-interned paths, `closure`, `plugin_closure`, `affected`, and `invalidate`.
- **032-283 (`squeal-impact` + `squeal-cli` `impact`/`reach`)**:
  - Owns: `rust/crates/squeal-graph/src/barrel.rs`, `rust/crates/squeal-impact/**`, `rust/crates/squeal-cli/src/impact.rs`, `rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-cli/tests/cli/impact.rs`.
  - Implements `squeal_graph::barrel::is_barrel` via `oxc_parser` matching `src/core/reach/modules.ts` (`es-module-lexer` facade + value import/re-export semantics).
  - Ports `src/core/reach/*` into `squeal-impact` (read-only `store.sqlite` + optional `code.sqlite`, never creating or migrating, `v: 3` facts, exact cuts, `--cut`, `--without-input`, `--group`, `--limit`, `--offset`, `--json`, stale closures/walks/coverage fallback, proposals, ranking, multi-path edit cost) and wires `squeal impact` + hidden deprecated `squeal reach` into `squeal-cli`.
  - Proves CLI parity against TypeScript `test/reach/*.test.ts` scenarios (exit 0/1/2, D9 JSON bytes, text formatting, stderr deprecation notice for `reach` suppressed under `--json`).
