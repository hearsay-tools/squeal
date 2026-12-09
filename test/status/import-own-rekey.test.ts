import { describe, expect, it } from "vitest";
import { encodeSegment, keyFromSegments } from "../../src/core/keys/check-key.js";
import {
  configFieldHash,
  type EnvironmentDescriptor,
} from "../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { importLines } from "../../src/core/status/import-lines.js";
import { readImports } from "../../src/core/status/imports.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { importResults } from "../../src/core/store/transfer-import.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { StatusSnapshot } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Spec 018 D5 as amended 2026-12-05 (row 018-79,
 * `research/import-shared-closure.md` Q4): a file whose environment D10
 * finds equal to CI's and whose re-key this worktree refused for its own
 * list reads "closure list differs"; it read "environment differs" with no
 * difference named, since the environment was tested first. A blocking
 * environment still reads "environment differs", the difference named.
 */

const HERE = "0123456789abcdef";
const OTHER = "fedcba9876543210";
const TEST = "t/a.test.ts";
const REF = { project: "", path: TEST };
const DATA = "data/value.txt";
const LIST = [DATA, TEST];
const BLOBS: ReadonlyMap<string, string> = new Map([
  [TEST, "1".repeat(40)],
  [DATA, "2".repeat(40)],
]);
const COMMIT = "c".repeat(40);

function descriptor(parts: Partial<EnvironmentDescriptor> = {}): EnvironmentDescriptor {
  return {
    keyFormat: KEY_FORMAT_VERSION,
    project: "",
    runnerName: "vitest",
    runnerVersion: "4.1.10",
    adapterVersion: "7",
    nodeVersion: "v24.22.1",
    platform: "linux",
    arch: "x64",
    installedDependencies: "deps",
    env: { names: [], hash: "none" },
    config: { root: "r", allowOnly: configFieldHash(true) },
    files: [],
    ci: false,
    browser: false,
    ...parts,
  };
}

/** CI rejects focused tests: D10 lets its pass re-key to a worktree that allows them. */
const CI = descriptor({ config: { root: "r", allowOnly: configFieldHash(false) }, ci: true });

const exportedKey = keyFromSegments(
  "env-ci",
  REF,
  LIST.map((p) => encodeSegment(p, BLOBS.get(p) ?? null)),
  "",
  "",
);

function bundle(): ResultsBundle {
  return {
    format: "squeal-results/1",
    header: {
      squealVersion: "0.0.0",
      keyFormat: KEY_FORMAT_VERSION,
      commit: COMMIT,
      dirty: false,
      createdAt: 1,
      source: { kind: "local" },
    },
    environments: [{ project: "", hash: "env-ci", descriptor: CI }],
    testFiles: [
      {
        ...REF,
        key: exportedKey,
        closure: { paths: LIST, complete: true, method: "static imports plus declared inputs" },
        observed: {},
        keyParts: { dependencies: "", runtime: "" },
      },
    ],
    observedStartup: [],
    results: [
      {
        project: "",
        testPath: TEST,
        kind: "test",
        fullName: "passes",
        location: null,
        key: exportedKey,
        outcome: "pass",
        durationMs: 3,
      },
    ],
  };
}

/** A worktree in `local`, keyed at `key`, its list `list`; the import re-keyed by `importer`'s list. */
function imported(local: EnvironmentDescriptor, list: readonly string[], importer = HERE): Store {
  const store = open(fakeCommonDir());
  for (const id of [HERE, OTHER]) {
    recordWorktreeEnvironments(store, id, [{ hash: `env-${id}`, descriptor: local }], 1);
  }
  store.testFileKeys.upsertMany([
    { worktreeId: HERE, testFile: REF, key: "k-here", revision: 1, pending: null },
  ]);
  importResults(store, bundle(), {
    importId: "imp",
    fileHash: "h",
    now: 10,
    rekeying: { worktreeId: importer, blobs: BLOBS, gitEntry: null, closure: () => list },
  });
  return store;
}

function statusOf(store: Store) {
  const imports = readImports(store, HERE, store.testFileKeys.list(HERE), []);
  return { imports, lines: importLines({ imports } as unknown as StatusSnapshot) };
}

describe("status of a file whose re-key this worktree refused (018 D5, row 018-79)", () => {
  it("reads closure list differs when D10 finds the environments equal and the list lacks an exported input", () => {
    const store = imported(descriptor(), [TEST]);
    expect(importRekeys(store, HERE)).toMatchObject([{ refused: "list", key: null }]);
    const { imports, lines } = statusOf(store);
    expect(imports).toMatchObject([
      { currentFiles: 0, notCurrent: { environment: 0, closure: 1 }, environmentDifferences: [] },
    ]);
    expect(lines[1]).toBe("  Not current: 1 closure list differs");
  });

  it("still reads environment differs, the difference named, when the environment blocks", () => {
    const store = imported(descriptor({ platform: "darwin" }), LIST);
    expect(importRekeys(store, HERE)).toMatchObject([{ refused: "environment", key: null }]);
    const { imports } = statusOf(store);
    expect(imports).toMatchObject([{ notCurrent: { environment: 1, closure: 0 } }]);
    expect(imports[0]?.environmentDifferences).toEqual([
      "platform linux in the export, darwin here",
    ]);
  });

  it("reads another worktree's re-key as none of its own", () => {
    const store = imported(descriptor(), LIST, OTHER);
    expect(importRekeys(store, OTHER)).toMatchObject([{ refused: null }]);
    expect(importRekeys(store, HERE)).toEqual([]);
    const { imports } = statusOf(store);
    // No re-key here: the file is at CI's key, and D10 finds the environments equal.
    expect(imports).toMatchObject([{ currentFiles: 0, notCurrent: { environment: 0 } }]);
  });
});
