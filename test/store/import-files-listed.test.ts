import { describe, expect, it } from "vitest";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import {
  exportedFiles,
  identityFiles,
  importFiles,
  listedImportFiles,
} from "../../src/core/store/imports.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { counted, type ImportRows, storeWith, writeImports } from "../status/import-batch-store.js";
import { fakeCommonDir, open } from "./helpers.js";

/*
 * Row 018-83: `listedImportFiles` reads what `importFiles`, `exportedFiles`
 * and `identityFiles` read of each import, less the files not listed, in
 * their orders, with the same few statements for any number of imports.
 */

const LISTED: TestFileRef[] = ["t/b", "t/a", "t/c"].map((path) => ({ project: "", path }));

function imports(n: number): ImportRows[] {
  return Array.from({ length: n }, (_, i) => ({
    id: `imp-${i}`,
    importedAt: i,
    stored: [
      ["t/c", `kc-${i}`, "e"],
      ["t/a", `ka-${i}`, "e"],
      ["u/x", `kx-${i}`, "e"],
    ],
    exported: [
      ["t/a", `ka-${i}`, "e"],
      ["u/x", `kx-${i}`, "e"],
    ],
    further: [
      [
        ["t/c", "kc", "e1"],
        ["u/x", "kx", "e1"],
      ],
      [
        ["t/b", "kb", "e2"],
        ["t/a", "ka", "e2"],
      ],
    ],
  }));
}

const listedOnly = (files: readonly { project: string; path: string }[]) =>
  files.filter((f) => LISTED.some((l) => testFileId(l) === testFileId(f)));

/** The per-import readers' rows, less the files not listed. */
function perImport(store: Store, id: string) {
  return {
    stored: listedOnly(importFiles(store, id)),
    exported: listedOnly(exportedFiles(store, id)),
    further: listedOnly(identityFiles(store, id)),
  };
}

describe("listedImportFiles reads every import's listed rows at once (row 018-83)", () => {
  it("reads what the per-import readers read of the listed files, in their orders", () => {
    const store = storeWith([]);
    writeImports(store, imports(4));
    const of = listedImportFiles(store, ["imp-0", "imp-2", "imp-3"], LISTED);
    for (const id of ["imp-0", "imp-2", "imp-3"]) expect(of(id)).toEqual(perImport(store, id));
    expect(of("imp-2").further.map((f) => [f.path, f.environment])).toEqual([
      ["t/c", "e1"],
      ["t/a", "e2"],
      ["t/b", "e2"],
    ]);
    // An import not asked for, or no listed file, reads none.
    expect(of("imp-1")).toEqual({ stored: [], exported: [], further: [] });
    expect(listedImportFiles(store, ["imp-0"], [])("imp-0")).toEqual({
      stored: [],
      exported: [],
      further: [],
    });
  });

  it("runs four statements for 200 imports as for 2", () => {
    const store = storeWith([]);
    writeImports(store, imports(200));
    const ids = (n: number) => Array.from({ length: n }, (_, i) => `imp-${i}`);
    expect(counted(() => listedImportFiles(store, ids(2), LISTED)).statements).toBe(4);
    const all = counted(() => listedImportFiles(store, ids(200), LISTED));
    expect(all.statements).toBe(4);
    expect(all.value("imp-199")).toEqual(perImport(store, "imp-199"));
  });

  it("reads `import_files` alone without the exported and identity tables, and nothing without the import tables", () => {
    const store = storeWith([]);
    expect(listedImportFiles(store, ["imp-0"], LISTED)("imp-0")).toEqual({
      stored: [],
      exported: [],
      further: [],
    });
    const [first] = imports(1);
    writeImports(store, [{ id: "imp-0", importedAt: 0, stored: first?.stored ?? [] }]);
    connectionOf(store).db.exec("DROP TABLE import_exported_files; DROP TABLE import_identities");
    const of = counted(() => listedImportFiles(store, ["imp-0"], LISTED));
    expect(of.statements).toBe(2);
    expect(of.value("imp-0")).toEqual({
      stored: listedOnly(importFiles(store, "imp-0")),
      exported: [],
      further: [],
    });
  });

  it("reads none from a store without a connection, a test's fake", () => {
    const real = open(fakeCommonDir());
    const fake = new Proxy(real, {}) as Store;
    expect(listedImportFiles(fake, ["imp"], LISTED)("imp")).toEqual({
      stored: [],
      exported: [],
      further: [],
    });
  });
});
