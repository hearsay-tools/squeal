# Store contracts (spec 032 D5)

`schema.sql` and `rows.jsonl` pin what Squeal's three SQLite stores hold and how their encoded columns decode. TypeScript generates them; `store.test.ts` fails when they drift. Row 032-03.

Regenerate after a deliberate schema or encoding change, in that change's own commit, and add a `rust-parity` row to spec 032's board (spec D3):

```sh
pnpm exec tsx test/contracts/store/generate.ts --write
```

## How they are made

`generate.ts` opens fresh `store.sqlite`, `code.sqlite` and `lint.sqlite` in a temporary common dir with their real openers (`create: true`, complexity and lint on). It forces every lazy table, index and trigger: a daemon's registration (`ensureBirthMarks`, `ensureWriteMarkers`), an import's tables (`ensureImportTables`, `recordRekeys` with no file), and the first-write tables through their real writers (`rows-lazy.ts`). Rows are written through the real repositories with the pinned clock of `fixture.ts`. The two write-marker values in `meta` (`states-marker.<wt>`, `closure-writes`) are random by design (`write-markers.ts`); the generator sets them to `00000000000000ff` before the dump. Nothing else is rewritten. Two runs give the same bytes, on Node 22.19 (SQLite 3.50.4, zlib 1.3.1) and Node 26.13 (SQLite 3.54.0, zlib 1.3.2).

## `schema.sql`

One section per store, each starting with a line `-- database: <file>`. A section holds:

1. the file's persistent pragmas as statements: `application_id`, `auto_vacuum`, `encoding`, `page_size`, `user_version`; `journal_mode` (`wal`) as a comment;
2. every `sqlite_schema` entry, ordered by type (table, index, trigger, view) and then by name in code-unit order. Each entry is SQLite's own `sql` text plus `;`. A blank line ends an entry; no entry holds one. Entries SQLite makes itself (`sqlite_sequence`, `sqlite_autoindex_*`) are comments.

Tables, per research `frozen-store-and-keys.md` 1 (checked by `store.test.ts`):

- `store.sqlite`, versioned: `meta`, `worktrees`, `revisions`, `file_hashes`, `test_files`, `test_file_keys`, `checks`, `failure_texts`, `results`, `checkpoints`, `runs`, `known_states`, `transitions`, `consumers`, `consumer_views`. Lazy: `environments`, `worktree_environment_hashes`, `test_file_imports`, `environment_walks`, `test_file_closure_paths`, `test_file_list_walks`, `test_file_own_walks`, `test_file_list_package_views`, `request_covered_files`, `imports`, `import_files`, `import_exported_files`, `import_identities`, `import_rekeys`, `state_born`. Lazy indexes and triggers: `STORE_INDEXES` (4), `request_covered_files_by_worktree`, 2 `squeal_born_*`, 9 `squeal_marker_*`.
- `code.sqlite`: `meta`, `counts`, `files`, `checks`, `states`, `transitions`, `views`, `coverage`; lazy `coverage_parts`; `CODE_INDEXES` (8) and `coverage_parts_used`. The retired `states_by_blob` is not made by this release.
- `lint.sqlite`: `meta`, `checks`, `results`, `states`, `transitions`, `views`; `LINT_INDEXES` (`views_by_check`).

Row 025-58's `worktree_listing_views` is not on this base; whichever of 025-58 and Wave 0 lands second regenerates both files.

## `rows.jsonl`

One JSON object per row: `{"db": <file>, "table": <name>, "row": {...}, "decoded": {...}}`. Tables in code-unit name order, `sqlite_sequence` included; rows ordered by every column in declared order (SQLite's `ORDER BY` on the stored values). `row` maps each column, in declared order, to its stored value tagged with SQLite's storage class:

| Storage class | JSON |
|---|---|
| NULL | `null` |
| INTEGER | `{"integer": 5}` (every value is a safe JSON integer; the generator refuses others) |
| REAL | `{"real": 12.5}` (a whole real prints without a fraction, `{"real": 3}`) |
| TEXT | `{"text": "..."}` |
| BLOB | `{"blob": "<lowercase hex>"}` |

`decoded` appears when an encoded column of the row has a decoded form (`ENCODED` in `row-dump.ts`):

- `json`: the text parsed as JSON (`revisions.changes`, `runs.test_files`, `environments.descriptor`, `counts.functions`, `results.findings`, ...);
- `json-if-object`: a `meta.value` that parses to a JSON object or array; other meta values have none;
- `deflate-json`: the blob inflated as raw deflate (no zlib header) with a sync flush, then parsed (`test_file_imports.imports`, `environment_walks.imports`, `test_file_closure_paths.paths`, `coverage.record`, `coverage_parts.part`). Coverage pieces end byte-aligned, not with a final block.

A text value outside `ENCODED` that parses to a JSON object or array fails the generator, and so does an `ENCODED` entry that names no column, so the list stays complete.

Hashes (`failure_texts.id`, `test_file_list_walks.walk_hash`, the walk views) have no decoded form; their inputs are pinned by the key vectors (row 032-02).

## Loading them into another database

`load.ts` is the procedure, and `store.test.ts` proves it gives back the same dump. Per section, in an empty database:

1. run the pragma and `CREATE TABLE` entries;
2. insert the section's rows, every table but `sqlite_sequence`;
3. delete every `sqlite_sequence` row (step 2 set each counter to its table's largest id), then insert the dumped `sqlite_sequence` rows: a counter can be larger than the largest id;
4. run the index and trigger entries. Triggers go last: a trigger fired by the load would write `meta` and `state_born` rows beside the dumped ones.

Bind integers as 64-bit integers, reals as doubles, blobs from hex.
