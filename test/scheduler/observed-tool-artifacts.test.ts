import { afterEach, describe, expect, it } from "vitest";
import { readHead } from "../../src/core/daemon-loop/head.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { isObservedToolArtifact, ObservedSets } from "../../src/core/keys/observed.js";
import { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import { inputsOfReads } from "../../src/core/scheduler/observed.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { initRepo, tempDir, writeFile } from "../hash/git-repo.js";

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
});
