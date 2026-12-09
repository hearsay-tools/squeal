import { describe, expect, it } from "vitest";
import { encodeSegment, keyFromSegments } from "../../src/core/keys/check-key.js";
import {
  configFieldHash,
  type EnvironmentDescriptor,
} from "../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { runtimeFilesMetaKey } from "../../src/core/keys/runtime-applied.js";
import { importLines } from "../../src/core/status/import-lines.js";
import { readImports } from "../../src/core/status/imports.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { importResults } from "../../src/core/store/transfer-import.js";
import { importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { StatusSnapshot } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 018-81 (spec 018 D5, `research/import-shared-closure-proof.md` limit
 * 1): an imported file this worktree holds no key for reads "no local key
 * yet", whatever its re-key record or list says; it read "closure list
 * differs" first. Where this worktree's applied runtime files (spec 026
 * D28.3) record a runtime file missing or not a regular file for such a
 * file, the import names each path once, as text and as data.
 */

const HERE = "0123456789abcdef";
const ENV_FILE = ".ai/qa/test-env.json";
const DATA = "data/value.txt";
const COMMIT = "c".repeat(40);
const A = { project: "", path: "e2e/a.e2e.ts" };
const B = { project: "", path: "e2e/b.e2e.ts" };

const CI: EnvironmentDescriptor = {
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
};

const listOf = (ref: TestFileRef) => [DATA, ref.path];
const blob = (path: string) => (path === DATA ? "2".repeat(40) : "1".repeat(40));
const keyOf = (ref: TestFileRef) =>
  keyFromSegments(
    "env-ci",
    ref,
    listOf(ref).map((p) => encodeSegment(p, blob(p))),
    "",
    "",
  );

function bundle(refs: readonly TestFileRef[]): ResultsBundle {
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
    testFiles: refs.map((ref) => ({
      ...ref,
      key: keyOf(ref),
      closure: {
        paths: listOf(ref),
        complete: true,
        method: "static imports plus declared inputs",
      },
      observed: {},
      keyParts: { dependencies: "", runtime: "" },
    })),
    observedStartup: [],
    results: refs.map((ref) => ({
      project: "",
      testPath: ref.path,
      kind: "test" as const,
      fullName: "passes",
      location: null,
      key: keyOf(ref),
      outcome: "pass" as const,
      durationMs: 3,
    })),
  };
}

/**
 * A worktree in CI's environment listing `refs` with no key, the import
 * re-keyed by `list`, and `missing` recorded as its applied runtime files'
 * conflicts for each file.
 */
function imported(
  refs: readonly TestFileRef[],
  list: (ref: TestFileRef) => readonly string[],
  missing: readonly { path: string; reason: string }[] = [],
): Store {
  const store = open(fakeCommonDir());
  recordWorktreeEnvironments(store, HERE, [{ hash: `env-${HERE}`, descriptor: CI }], 1);
  store.testFileKeys.upsertMany(
    refs.map((testFile) => ({ worktreeId: HERE, testFile, key: null, revision: 1, pending: null })),
  );
  if (missing.length > 0) {
    store.meta.set(
      runtimeFilesMetaKey(HERE),
      JSON.stringify({
        signature: "s",
        readers: refs.map((testFile) => ({
          testFile,
          key: null,
          paths: [],
          conflicts: missing,
          verified: false,
        })),
        notes: [],
      }),
    );
  }
  const blobs = new Map(refs.flatMap((ref) => listOf(ref).map((p) => [p, blob(p)] as const)));
  importResults(store, bundle(refs), {
    importId: "imp",
    fileHash: "h",
    now: 10,
    rekeying: { worktreeId: HERE, blobs, gitEntry: null, closure: list },
  });
  return store;
}

function statusOf(store: Store) {
  const imports = readImports(store, HERE, store.testFileKeys.list(HERE), []);
  return { imports, lines: importLines({ imports } as unknown as StatusSnapshot) };
}

describe("an imported file with no local key (018 D5, row 018-81)", () => {
  it("reads no local key yet when its re-key was refused for its list", () => {
    const store = imported([A], (ref) => [ref.path]);
    expect(importRekeys(store, HERE)).toMatchObject([{ refused: "list", key: null }]);
    const { imports, lines } = statusOf(store);
    expect(imports).toMatchObject([{ notCurrent: { closure: 0, noKey: 1 } }]);
    expect(lines[1]).toBe("  Not current: 1 no local key yet");
  });

  it("reads no local key yet when its re-key was made and the stored list differs, as in Squawk's browser specs", () => {
    const store = imported([A], listOf);
    // The store's list for the file, another worktree's walk, lacks an exported input.
    store.testFiles.put({
      testFile: A,
      closure: {
        testFile: A,
        paths: [A.path] as never,
        complete: true,
        method: "static imports plus declared inputs",
      },
      updatedAt: 1,
      updatedBy: "other",
    });
    expect(importRekeys(store, HERE)).toMatchObject([{ refused: null }]);
    const { imports } = statusOf(store);
    expect(imports).toMatchObject([{ currentFiles: 0, notCurrent: { closure: 0, noKey: 1 } }]);
  });

  it("names each missing runtime file once per import, as text and as data", () => {
    const store = imported([A, B], (ref) => [ref.path], [{ path: ENV_FILE, reason: "missing" }]);
    const { imports, lines } = statusOf(store);
    expect(imports).toMatchObject([
      { notCurrent: { noKey: 2 }, noKeyInputs: [{ path: ENV_FILE, reason: "missing" }] },
    ]);
    expect(lines[1]).toBe(`  Not current: 2 no local key yet (${ENV_FILE} missing)`);
  });

  it("names no input when the store records none, and leaves conflicts that block no key out", () => {
    const store = imported([A], (ref) => [ref.path], [
      { path: "x.json", reason: "declared input" },
    ]);
    const { imports, lines } = statusOf(store);
    expect(imports[0]?.noKeyInputs).toBeUndefined();
    expect(lines[1]).toBe("  Not current: 1 no local key yet");
  });
});
