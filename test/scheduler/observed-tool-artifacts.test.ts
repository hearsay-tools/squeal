import { afterEach, describe, expect, it } from "vitest";
import { readHead } from "../../src/core/daemon-loop/head.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { encodeSegment, keyFromSegments } from "../../src/core/keys/check-key.js";
import {
  configFieldHash,
  type EnvironmentDescriptor,
} from "../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import {
  addMissingEntries,
  isObservedToolArtifact,
  ObservedSets,
  observedMetaKey,
} from "../../src/core/keys/observed.js";
import { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import { inputsOfReads } from "../../src/core/scheduler/observed.js";
import { recordWorktreeEnvironments } from "../../src/core/store/environments.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { importResults } from "../../src/core/store/transfer-import.js";
import { rekeyingHere } from "../../src/core/store/transfer-lists.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { initRepo, tempDir, writeFile } from "../hash/git-repo.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Row 011-484: a test that walks or copies a Python subtree reads the
 * virtualenv and the tool caches `uv`, `ruff` and `pytest` keep there. Those
 * are no input of the test: they are dropped from observed runtime inputs at
 * the record (`inputsOfReads`) and at every read of the shared set
 * (`effectiveObserved`), so a store that holds them already sheds them from
 * closures, extra files and file hashes at the next start.
 */

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

describe("isObservedToolArtifact (row 011-484)", () => {
  it.each([
    ".venv/bin/python",
    ".venv",
    ".venv/",
    ".venv312/lib/site.py",
    "py/.venv-dev/pyvenv.cfg",
    "pkg/__pycache__/mod.cpython-314.pyc",
    "pkg/__pycache__/",
    ".pytest_cache/v/cache/nodeids",
    "pkg/.ruff_cache/",
    "pkg/.ruff_cache/CACHEDIR.TAG",
    ".mypy_cache/3.14/mod.json",
    ".tox/py314/bin/python",
    ".nox/tests/",
    ".hypothesis/examples/x",
    "__pypackages__/3.14/lib/a.py",
    "pkg/a.pyc",
    "pkg/a.pyo",
  ])("drops %s", (path) => {
    expect(isObservedToolArtifact(path)).toBe(true);
  });

  it.each([
    ".env",
    "ignored/build.txt",
    ".ai/qa/test-env.json",
    "venv_helper.py",
    "src/venv/config.ts",
    "src/venv/a.py",
    "src/mypy_helper.py",
    "pkg/a.py",
    "pkg/a.pyc.txt",
    "pkg/",
    "./",
  ])("keeps %s", (path) => {
    expect(isObservedToolArtifact(path)).toBe(false);
  });
});

const ARTIFACTS = [
  ".venv/bin/python",
  ".venv/",
  "pkg/__pycache__/mod.cpython-314.pyc",
  "pkg/__pycache__/",
  "pkg/.ruff_cache/CACHEDIR.TAG",
  "pkg/.ruff_cache/",
  ".pytest_cache/v/cache/nodeids",
  ".mypy_cache/3.14/mod.json",
  "pkg/a.pyc",
];

function pythonRepo(): AbsolutePath {
  const { path, cleanup } = tempDir("squeal-011-484-");
  cleanups.push(cleanup);
  initRepo(path, {
    ".gitignore": [
      ".venv/",
      "__pycache__/",
      ".ruff_cache/",
      ".pytest_cache/",
      ".mypy_cache/",
      "*.pyc",
      "ignored/",
      ".env",
      "",
    ].join("\n"),
    "pkg/mod.py": "x = 1\n",
    "test/a.test.ts": "// a\n",
  });
  for (const file of ARTIFACTS.filter((p) => !p.endsWith("/"))) writeFile(path, file, "cache\n");
  writeFile(path, "ignored/build.txt", "build\n");
  writeFile(path, ".env", "A=1\n");
  return path as AbsolutePath;
}

describe("inputsOfReads (row 011-484)", () => {
  it("drops tool-cache and virtualenv files and listings the run did not write, keeping other ignored inputs", async () => {
    const root = pythonRepo();
    const files = ARTIFACTS.filter((p) => !p.endsWith("/"));
    const listed = ARTIFACTS.filter((p) => p.endsWith("/")).map((p) => p.slice(0, -1));
    const { inputs } = await inputsOfReads(
      root,
      [
        {
          closure: new Set(["test/a.test.ts"]),
          observed: {
            paths: [...files, "ignored/build.txt", ".env", "pkg/mod.py"],
            directories: [...listed, "pkg"],
          },
        },
      ],
      (directory) => [`${directory}/`],
    );
    expect([...(inputs[0] ?? [])].sort()).toEqual(
      [".env", "ignored/build.txt", "pkg/", "pkg/mod.py"].sort(),
    );
  });
});

const A: TestFileRef = { project: "py", path: "test/a.test.ts" };
const ENVIRONMENT: RunnerEnvironment = {
  project: "py",
  runnerName: "tool-artifacts",
  runnerVersion: "1",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
};
const STORED: RelativePath[] = [
  ".venv/bin/python",
  "pkg/.ruff_cache/CACHEDIR.TAG",
  "pkg/.ruff_cache/",
  "ignored/build.txt",
];

async function keyed(root: AbsolutePath, store: Store): Promise<WorktreeKeys> {
  const keys = new WorktreeKeys({
    root,
    worktreeId: worktreeIdFor(root),
    store,
    hasher: createFsHasher(root, "sha1"),
    objectFormat: "sha1",
    policy: { ...DEFAULT_POLICY, observe: { ...DEFAULT_POLICY.observe, runtimeInputs: true } },
    squealVersion: "0.0.0-test",
    env: {},
    onExtraFiles: () => {},
    now: () => Date.now(),
    note: () => {},
  });
  await keys.bootstrap(() => readHead(root));
  await keys.setEnvironments([ENVIRONMENT]);
  keys.setClosure({ testFile: A, paths: [A.path] });
  await keys.trackUntracked();
  return keys;
}

describe("WorktreeKeys over a store that holds tool artifacts (row 011-484)", () => {
  it("sheds them from the closure, the extra files and the file hashes at the next start", async () => {
    const root = pythonRepo();
    const opened = openStore(`${root}/.git`, { busyTimeoutMs: 10_000 });
    if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
    const store = opened;
    cleanups.unshift(() => store.close());
    // A release before the row stored the artifacts and hashed them as extra files.
    new ObservedSets(store).add(A, STORED);
    const before = await keyed(root, store);
    await before.track([".venv/bin/python", "pkg/.ruff_cache/CACHEDIR.TAG"]);
    const hashed = () => store.fileHashes.list(worktreeIdFor(root)).map((r) => r.path);
    expect(hashed()).toEqual(expect.arrayContaining([".venv/bin/python"]));

    const keys = await keyed(root, store);
    expect(keys.effectiveObserved(A, STORED)).toEqual(["ignored/build.txt"]);
    expect(keys.index.closure(A)?.paths).toEqual(["ignored/build.txt", A.path]);
    expect(keys.extraFiles()).toEqual(["ignored/build.txt"]);
    expect(hashed()).not.toContain(".venv/bin/python");
    expect(hashed()).not.toContain("pkg/.ruff_cache/CACHEDIR.TAG");
    expect(hashed()).toContain("ignored/build.txt");
  });

  it("sheds artifacts persisted in test_files.closure when restored via setClosure(..., true), while keeping pytest environment.files (review 0.1.722 B1)", async () => {
    const root = pythonRepo();
    writeFile(root, ".venv/pyvenv.cfg", "home = /usr/bin\n");
    const opened = openStore(`${root}/.git`, { busyTimeoutMs: 10_000 });
    if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
    const store = opened;
    cleanups.unshift(() => store.close());
    const envWithVenv: RunnerEnvironment = { ...ENVIRONMENT, files: [".venv/pyvenv.cfg"] };

    // Simulate an older store: observed.* + persisted combined test_files closure + cached hashes.
    new ObservedSets(store).add(A, STORED);
    store.testFiles.put({
      testFile: A,
      closure: {
        testFile: A,
        paths: [...STORED, A.path].sort(),
        complete: false,
        method: "static imports plus declared inputs",
      },
      updatedAt: Date.now(),
      updatedBy: worktreeIdFor(root),
    });
    const before = await keyed(root, store);
    await before.track([".venv/bin/python", ".venv/pyvenv.cfg", "pkg/.ruff_cache/CACHEDIR.TAG"]);
    const hashed = () => store.fileHashes.list(worktreeIdFor(root)).map((r) => r.path);
    expect(hashed()).toEqual(
      expect.arrayContaining([
        ".venv/bin/python",
        ".venv/pyvenv.cfg",
        "pkg/.ruff_cache/CACHEDIR.TAG",
      ]),
    );

    // Next daemon startup restores record.closure.paths via setClosure(..., true) as bootstrap.ts does.
    const keys = new WorktreeKeys({
      root,
      worktreeId: worktreeIdFor(root),
      store,
      hasher: createFsHasher(root, "sha1"),
      objectFormat: "sha1",
      policy: { ...DEFAULT_POLICY, observe: { ...DEFAULT_POLICY.observe, runtimeInputs: true } },
      squealVersion: "0.0.0-test",
      env: {},
      onExtraFiles: () => {},
      now: () => Date.now(),
      note: () => {},
    });
    await keys.bootstrap(() => readHead(root));
    await keys.setEnvironments([envWithVenv]);
    const record = store.testFiles.get(A);
    expect(record).not.toBeNull();
    keys.setClosure({ testFile: A, paths: record?.closure.paths ?? [] }, true);
    await keys.trackUntracked();
    await keys.reconcileRuntime(() => readHead(root));

    expect(keys.index.closure(A)?.paths).toEqual(["ignored/build.txt", A.path]);
    expect(keys.keptClosure(A)?.paths).toEqual(["ignored/build.txt", A.path]);
    expect(keys.extraFiles()).toEqual([".venv/pyvenv.cfg", "ignored/build.txt"]);
    expect(hashed()).not.toContain(".venv/bin/python");
    expect(hashed()).not.toContain("pkg/.ruff_cache/CACHEDIR.TAG");
    expect(hashed()).toContain(".venv/pyvenv.cfg");
    expect(hashed()).toContain("ignored/build.txt");
  });
});

describe("an import re-keyed over a store that holds tool artifacts (row 011-484, 018 D11)", () => {
  const REF = { project: "", path: "t/a.test.ts" };
  const BLOBS = new Map([
    [REF.path, "1".repeat(40)],
    ["src/a.ts", "2".repeat(40)],
  ]);
  const PARTS = { dependencies: "deps", runtime: "" };
  const METHOD = "static imports plus declared inputs" as const;
  const descriptor: EnvironmentDescriptor = {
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
    config: { root: "r", allowOnly: configFieldHash(false) },
    files: [],
    ci: false,
    browser: false,
  };
  const keyAt = (environment: string, paths: readonly string[]) =>
    keyFromSegments(
      environment,
      REF,
      paths.map((p) => encodeSegment(p, BLOBS.get(p) ?? null)),
      PARTS.dependencies,
      PARTS.runtime,
    );

  it("keys the import as a daemon here does, without the stored virtualenv and cache paths", () => {
    const store = open(fakeCommonDir());
    recordWorktreeEnvironments(store, "here", [{ hash: "env-here", descriptor }], 1);
    store.transaction(() =>
      addMissingEntries(store, observedMetaKey(""), {
        [REF.path]: [".venv/bin/python", "pkg/.ruff_cache/", "src/a.ts"],
      }),
    );
    const list = ["src/a.ts", REF.path];
    const exported = keyAt("env-ci", list);
    const bundle: ResultsBundle = {
      format: "squeal-results/1",
      header: {
        squealVersion: "0.0.0",
        keyFormat: KEY_FORMAT_VERSION,
        commit: "c".repeat(40),
        dirty: false,
        createdAt: 1,
        source: { kind: "local" },
      },
      environments: [{ project: "", hash: "env-ci", descriptor }],
      testFiles: [
        {
          ...REF,
          key: exported,
          closure: { paths: list, complete: true, method: METHOD },
          observed: {},
          keyParts: PARTS,
        },
      ],
      observedStartup: [],
      results: [
        {
          project: "",
          testPath: REF.path,
          kind: "test",
          fullName: "passes",
          location: null,
          key: exported,
          outcome: "pass",
          durationMs: 3,
        },
      ],
    };
    const result = importResults(store, bundle, {
      importId: "imp",
      fileHash: "h",
      now: 10,
      // Row 018-79: `squeal import` with no daemon keys over the stored list (`storedClosure`).
      rekeying: rekeyingHere(store, "here", "/no-git", BLOBS, []),
    });
    expect(result).toMatchObject({ results: 1, rekeyed: 1 });
    expect(store.results.byKey(keyAt("env-here", list), 0)).toHaveLength(1);
  });

  it("strips tool artifacts persisted in a pre-existing local test_files row during import rekeying (review 0.1.722 B1)", () => {
    const store = open(fakeCommonDir());
    recordWorktreeEnvironments(store, "here", [{ hash: "env-here", descriptor }], 1);
    const list = ["src/a.ts", REF.path];
    // Pre-existing contaminated local closure row from a release before row 011-484.
    store.testFiles.put({
      testFile: REF,
      closure: {
        testFile: REF,
        paths: [".venv/bin/python", "pkg/.ruff_cache/", "pkg/.ruff_cache/CACHEDIR.TAG", ...list],
        complete: false,
        method: METHOD,
      },
      updatedAt: 5,
      updatedBy: "here",
    });
    store.transaction(() =>
      addMissingEntries(store, observedMetaKey(""), {
        [REF.path]: [".venv/bin/python", "pkg/.ruff_cache/", "src/a.ts"],
      }),
    );
    const exported = keyAt("env-ci", list);
    const bundle: ResultsBundle = {
      format: "squeal-results/1",
      header: {
        squealVersion: "0.0.0",
        keyFormat: KEY_FORMAT_VERSION,
        commit: "c".repeat(40),
        dirty: false,
        createdAt: 1,
        source: { kind: "local" },
      },
      environments: [{ project: "", hash: "env-ci", descriptor }],
      testFiles: [
        {
          ...REF,
          key: exported,
          closure: { paths: list, complete: true, method: METHOD },
          observed: {},
          keyParts: PARTS,
        },
      ],
      observedStartup: [],
      results: [
        {
          project: "",
          testPath: REF.path,
          kind: "test",
          fullName: "passes",
          location: null,
          key: exported,
          outcome: "pass",
          durationMs: 3,
        },
      ],
    };
    const result = importResults(store, bundle, {
      importId: "imp-b1",
      fileHash: "h2",
      now: 10,
      // Row 018-79: `squeal import` with no daemon keys over the stored list (`storedClosure`).
      rekeying: rekeyingHere(store, "here", "/no-git", BLOBS, []),
    });
    expect(result).toMatchObject({ results: 1, rekeyed: 1 });
    expect(store.results.byKey(keyAt("env-here", list), 0)).toHaveLength(1);
  });
});
