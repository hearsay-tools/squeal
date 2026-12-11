import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import { generateStoreContracts, ROWS_FILE, SCHEMA_FILE, type StoreContracts } from "./generate.js";
import { loadSection, schemaSections } from "./load.js";
import { dumpDatabaseRows } from "./row-dump.js";
import { STORE_FILES } from "./stores.js";

/*
 * Row 032-03 (spec 032 D3, D5): the committed store contracts are what
 * TypeScript makes today. A schema or encoding change fails here until
 * `pnpm exec tsx test/contracts/store/generate.ts --write` regenerates both
 * files in the change's own commit, with a `rust-parity` row on spec 032's board.
 */

/**
 * Every table of `research/frozen-store-and-keys.md` 1, per store: the
 * versioned ones and the lazy ones, so a lazy path the generator stops
 * forcing fails here and not only as a smaller diff.
 */
const TABLES: Readonly<Record<(typeof STORE_FILES)[number], readonly string[]>> = {
  "store.sqlite": [
    "checkpoints",
    "checks",
    "consumer_views",
    "consumers",
    "environment_walks",
    "environments",
    "failure_texts",
    "file_hashes",
    "import_exported_files",
    "import_files",
    "import_identities",
    "import_rekeys",
    "imports",
    "known_states",
    "meta",
    "request_covered_files",
    "results",
    "revisions",
    "runs",
    "state_born",
    "test_file_closure_paths",
    "test_file_imports",
    "test_file_keys",
    "test_file_list_package_views",
    "test_file_list_walks",
    "test_file_own_walks",
    "test_files",
    "transitions",
    "worktree_environment_hashes",
    "worktree_listing_views",
    "worktrees",
  ],
  "code.sqlite": [
    "checks",
    "counts",
    "coverage",
    "coverage_parts",
    "files",
    "meta",
    "states",
    "transitions",
    "views",
  ],
  "lint.sqlite": ["checks", "meta", "results", "states", "transitions", "views"],
};

/** The lazy indexes and triggers of research 1, by store. */
const LAZY: Readonly<Record<(typeof STORE_FILES)[number], readonly string[]>> = {
  "store.sqlite": [
    "runs_open",
    "consumer_views_by_check",
    "known_states_non_pass",
    "known_states_import_origin",
    "request_covered_files_by_worktree",
    "squeal_born_known_states_insert",
    "squeal_born_known_states_delete",
    ...["known_states", "test_file_keys", "test_files"].flatMap((table) =>
      ["insert", "update", "delete"].map((event) => `squeal_marker_${table}_${event}`),
    ),
  ],
  "code.sqlite": [
    "coverage_stored",
    "coverage_recorded",
    "counts_keys",
    "states_failing",
    "states_edited",
    "states_non_pass",
    "states_complexity_blob",
    "views_by_check",
    "coverage_parts_used",
  ],
  "lint.sqlite": ["views_by_check"],
};

describe("store contracts (spec 032 D5)", () => {
  let generated: StoreContracts;
  beforeAll(async () => {
    generated = await generateStoreContracts();
  }, 60_000);

  it("schema.sql is what fresh stores hold, every lazy table, index and trigger made", () => {
    expect(generated.schema).toBe(readFileSync(SCHEMA_FILE, "utf8"));
  });

  it("rows.jsonl is what the real repositories write with the pinned clock", () => {
    expect(generated.rows).toBe(readFileSync(ROWS_FILE, "utf8"));
  });

  it("generates the same bytes twice: no random id or clock value is left", async () => {
    const again = await generateStoreContracts();
    expect(again.schema).toBe(generated.schema);
    expect(again.rows).toBe(generated.rows);
  }, 60_000);

  it("holds every table, lazy index and trigger of research table 1", () => {
    const sections = schemaSections(generated.schema);
    expect(sections.map((s) => s.name)).toEqual([...STORE_FILES]);
    for (const section of sections) {
      const name = section.name as (typeof STORE_FILES)[number];
      const tables = section.tables
        .map((entry) => /^CREATE TABLE (\w+)/.exec(entry)?.[1])
        .filter((table) => table !== undefined);
      expect(tables.sort(), name).toEqual([...TABLES[name]].sort());
      const made = section.rest.map((entry) => /^CREATE \w+ (\w+)/.exec(entry)?.[1]);
      for (const entry of LAZY[name]) expect(made, `${name} ${entry}`).toContain(entry);
    }
  });

  it("loads back: each section with its rows, then its indexes and triggers, dumps the same rows", () => {
    for (const section of schemaSections(generated.schema)) {
      const db = loadSection(section, generated.rows);
      try {
        const own = generated.rows
          .split("\n")
          .filter((line) => line.includes(`"db":"${section.name}"`));
        expect(dumpDatabaseRows(section.name, db, new Set())).toEqual(own);
      } finally {
        db.close();
      }
    }
  });
});
