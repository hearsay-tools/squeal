import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { readHead } from "../../src/core/daemon-loop/head.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { git } from "../hash/git-repo.js";

/*
 * Spec 026 D28.3 as amended 2026-12-03 (row 026-101): a tentative key of a
 * runtime-selected file's stored closure. It is the key a verified walk of
 * the same closure gives, any conflict leaves the file unkeyed, its
 * application reads unverified, and once a hit pins it every later re-key
 * keeps that key or leaves the file unkeyed.
 */

const DATA = ".runtime/descriptor.json";
const A: TestFileRef = { project: "browser", path: "test/a.test.ts" };
const SOURCE = "src/a.ts";
const environment: RunnerEnvironment = {
  project: A.project,
  runnerName: "fixture",
  runnerVersion: "1",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
};
const policy = (paths = [DATA], extra: Partial<Policy> = {}): Policy => ({
  ...DEFAULT_POLICY,
  ...extra,
  runtimeFiles: [{ project: A.project, tests: [A.path], paths }],
});
const STORED = { testFile: A, paths: [A.path, SOURCE] };

let root: string;
let store: Store;
function write(path: string, text = "one\n") {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
}
beforeEach(() => {
  root = realpathSync(mkdtempSync(join(tmpdir(), "sq-runtime-tentative-")));
  write(A.path, "// test\n");
  write(SOURCE, "// source\n");
  write("fixtures/input.json", "{}\n");
  write(".gitignore", ".runtime/\nnode_modules/\n");
  write("package.json", '{"name":"fixture","version":"1"}\n');
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "fixture"]);
  write(DATA);
  const opened = openStore(join(root, ".git"));
  if (isStoreOpenFailure(opened)) throw new Error(JSON.stringify(opened));
  store = opened;
});
afterEach(() => {
  store.close();
  rmSync(root, { recursive: true, force: true });
});

async function keysOf(selected = policy(), environments = [environment]) {
  const keys = new WorktreeKeys({
    root,
    worktreeId: "here",
    store,
    hasher: createFsHasher(root, "sha1"),
    objectFormat: "sha1",
    policy: selected,
    squealVersion: "0.0.0-test",
    env: {},
    onExtraFiles: () => {},
    now: () => Date.now(),
  });
  await keys.bootstrap(() => readHead(root));
  await keys.setEnvironments(environments);
  return keys;
}

/** `keys` with A's stored closure keyed tentatively. */
async function tentative(keys: WorktreeKeys) {
  keys.keyTentatively(STORED);
  await keys.trackUntracked();
  return keys;
}

async function changed(keys: WorktreeKeys, path: string) {
  const revision = await keys.reconcile(
    { trigger: "watch", paths: await statCandidates([path], createFsHasher(root, "sha1")) },
    () => readHead(root),
  );
  keys.index.rekey(revision?.changes.map((c) => c.path) ?? []);
}

describe("a tentative key (row 026-101)", () => {
  it("is the key a verified walk of the same closure gives, its application unverified", async () => {
    const walked = await keysOf();
    walked.setClosure(STORED);
    await walked.trackUntracked();
    const verified = walked.index.key(A);
    expect(verified).not.toBeNull();
    expect(walked.runtimeApplication(A)).toEqual({ paths: [DATA], conflicts: [], verified: true });

    const keys = await tentative(await keysOf());
    expect(keys.index.key(A)).toBe(verified);
    expect(keys.runtimeApplication(A)).toEqual({ paths: [DATA], conflicts: [], verified: false });
    expect(keys.runtimeUnresolved(), "still owed a walk").toEqual([A]);
  });

  it("a plain saved closure stays unkeyed, as before the row", async () => {
    const keys = await keysOf();
    keys.setClosure(STORED, true);
    await keys.trackUntracked();
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "runner closure is unverified" },
    ]);
  });

  it.each([
    ["a directory", () => policy([".runtime"]), "directory"],
    [
      "a declared input",
      () => policy(["fixtures/input.json"], { inputs: ["fixtures/input.json"] }),
      "declared input",
    ],
    ["package.json", () => policy([DATA, "package.json"]), "package manifest"],
    ["squeal.config.json", () => policy([DATA, "squeal.config.json"]), "policy file"],
  ])("is unkeyed when a runtime file is %s", async (_, selected, reason) => {
    const keys = await tentative(await keysOf(selected()));
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts.map((c) => c.reason)).toContain(reason);
    expect(
      keys.settleTentative(() => true),
      "put back",
    ).toEqual([A]);
    expect(keys.index.key(A)).toBeNull();
  });

  it("is unkeyed when the runtime file is an environment or startup file", async () => {
    const keys = await tentative(await keysOf(policy(), [{ ...environment, files: [DATA] }]));
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "project environment or startup module" },
    ]);
  });

  it("is unkeyed when the runtime file is an installed dependency", async () => {
    const patch = "patches/a.patch";
    write(patch);
    write("node_modules/.package-lock.json", JSON.stringify({ lockfileVersion: 3, packages: {} }));
    const keys = await tentative(await keysOf(policy([DATA, patch])));
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: patch, reason: "installed dependency" },
    ]);
  });

  it("is unkeyed when the runtime file is an observed module load", async () => {
    const keys = await keysOf();
    keys.markModules(A, [DATA]);
    await tentative(keys);
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "observed module load" },
    ]);
  });

  it("is unkeyed when the stored closure holds the runtime file", async () => {
    const keys = await keysOf();
    keys.keyTentatively({ testFile: A, paths: [...STORED.paths, DATA] });
    await keys.trackUntracked();
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "runner import, snapshot or unresolved candidate" },
    ]);
  });

  it("is unkeyed when the runtime file is missing at the lookup (D28.3, 2026-12-03)", async () => {
    rmSync(join(root, DATA));
    const keys = await tentative(await keysOf());
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A)).toEqual({
      paths: [],
      conflicts: [{ path: DATA, reason: "missing" }],
      verified: false,
    });
    expect(
      keys.settleTentative(() => true),
      "put back",
    ).toEqual([A]);
  });

  it("a verified walk applies a missing runtime file and keys it apart: no pass that read the file holds there (row 026-106)", async () => {
    const walked = await keysOf();
    walked.setClosure(STORED);
    await walked.trackUntracked();
    const present = walked.index.key(A);
    expect(present).not.toBeNull();
    rmSync(join(root, DATA));
    await changed(walked, DATA);
    expect(walked.rejudgeTentative([DATA]).map((c) => c.testFile)).toEqual([A]);
    expect(walked.runtimeApplication(A)).toEqual({
      paths: [DATA],
      conflicts: [],
      verified: true,
      missing: [DATA],
    });
    const missing = walked.index.key(A);
    expect(missing, "keyed, so an awake worktree runs it").not.toBeNull();
    expect(missing).not.toBe(present);
    // A walk that starts with the file missing keys there too.
    const fresh = await keysOf();
    fresh.setClosure(STORED);
    await fresh.trackUntracked();
    expect(fresh.index.key(A)).toBe(missing);
    // The file back keys as before; a bytes-only edit then assembles nothing.
    writeFileSync(join(root, DATA), "back\n");
    await changed(walked, DATA);
    expect(walked.rejudgeTentative([DATA]).map((c) => c.testFile)).toEqual([A]);
    expect(walked.index.key(A)).toBe(present);
    writeFileSync(join(root, DATA), "edited\n");
    await changed(walked, DATA);
    expect(walked.rejudgeTentative([DATA]), "the same files, the same key").toEqual([]);
    expect(walked.index.key(A)).toBe(present);
  });

  it("a miss is put back to the plain saved closure, unkeyed", async () => {
    const keys = await tentative(await keysOf());
    expect(keys.index.key(A)).not.toBeNull();
    expect(keys.settleTentative(() => false)).toEqual([A]);
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "runner closure is unverified" },
    ]);
    await keys.setEnvironments([environment]);
    expect(keys.index.key(A), "a re-key keeps it unkeyed").toBeNull();
  });
});

describe("a pinned tentative key: the same key or none (row 026-101)", () => {
  async function pinned(selected = policy()) {
    const keys = await tentative(await keysOf(selected));
    const key = keys.index.key(A);
    expect(key).not.toBeNull();
    expect(keys.settleTentative(() => true)).toEqual([]);
    expect(keys.index.key(A)).toBe(key);
    return { keys, key };
  }

  it("keeps its key across a re-read of the same environments and a re-key of the runtime file", async () => {
    const { keys, key } = await pinned();
    await keys.setEnvironments([environment]);
    expect(keys.index.key(A)).toBe(key);
    write(DATA, "two\n");
    await changed(keys, DATA);
    expect(keys.index.key(A), "a runtime file's bytes do not key it").toBe(key);
  });

  it("drops to unkeyed when a closure path changes, and takes the key back when it returns", async () => {
    const { keys, key } = await pinned();
    write(SOURCE, "// edited\n");
    await changed(keys, SOURCE);
    expect(keys.index.key(A)).toBeNull();
    write(SOURCE, "// source\n");
    await changed(keys, SOURCE);
    expect(keys.index.key(A), "the same bytes: the same key").toBe(key);
  });

  it("drops to unkeyed when an observed read joins its closure", async () => {
    const { keys } = await pinned(policy([DATA], { observe: { runtimeInputs: true } }));
    write("src/read.json", "{}\n");
    keys.addObserved(A, ["src/read.json"]);
    await keys.trackUntracked();
    expect(keys.index.key(A)).toBeNull();
  });

  it("drops to unkeyed when the rule's paths change", async () => {
    const { keys } = await pinned();
    keys.setPolicy(policy([DATA, ".runtime/more.json"]));
    await keys.trackUntracked();
    expect(keys.index.key(A)).toBeNull();
  });

  it("drops to unkeyed for good when discovery fails (unverifyRuntime)", async () => {
    const { keys } = await pinned();
    keys.unverifyRuntime([A.project]);
    expect(keys.index.key(A)).toBeNull();
    await keys.setEnvironments([environment]);
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([
      { path: DATA, reason: "runner closure is unverified" },
    ]);
  });

  it("ends at a caller's saved closure, as the woken baseline sets one before its walk", async () => {
    const { keys, key } = await pinned();
    keys.setClosure(STORED, true);
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeUnresolved()).toEqual([A]);
    keys.setClosure({ testFile: A, paths: [A.path, SOURCE] });
    expect(keys.index.key(A), "the walk's verified key").toBe(key);
    expect(keys.runtimeApplication(A).verified).toBe(true);
    expect(keys.runtimeUnresolved()).toEqual([]);
  });

  it("drops to unkeyed when its runtime file becomes a directory, and takes the key back as a file (rejudgeTentative)", async () => {
    const { keys, key } = await pinned();
    rmSync(join(root, DATA));
    mkdirSync(join(root, DATA));
    const moved = keys.rejudgeTentative([DATA]);
    expect(moved.map((c) => c.testFile)).toEqual([A]);
    expect(keys.index.key(A)).toBeNull();
    expect(keys.runtimeApplication(A)).toEqual({
      paths: [],
      conflicts: [{ path: DATA, reason: "directory" }],
      verified: false,
    });
    rmSync(join(root, DATA), { recursive: true });
    write(DATA, "three\n");
    expect(keys.rejudgeTentative([DATA]).map((c) => c.testFile)).toEqual([A]);
    expect(keys.index.key(A), "the same application: the pinned key").toBe(key);
  });

  it("drops to unkeyed when its runtime file is deleted, stays so as a directory, takes the key back as a file (review 0.1.742-r2 B1)", async () => {
    const { keys, key } = await pinned();
    rmSync(join(root, DATA));
    expect(keys.rejudgeTentative([DATA]).map((c) => c.testFile)).toEqual([A]);
    expect(keys.index.key(A), "deletion is a conflict for a pinned tentative key").toBeNull();
    expect(keys.runtimeApplication(A)).toEqual({
      paths: [],
      conflicts: [{ path: DATA, reason: "missing" }],
      verified: false,
    });
    mkdirSync(join(root, DATA));
    await keys.setEnvironments([environment]);
    expect(keys.index.key(A), "a directory there keeps it unkeyed").toBeNull();
    expect(keys.runtimeApplication(A).conflicts).toEqual([{ path: DATA, reason: "directory" }]);
    rmSync(join(root, DATA), { recursive: true });
    write(DATA, "three\n");
    expect(keys.rejudgeTentative([DATA]).map((c) => c.testFile)).toEqual([A]);
    expect(keys.index.key(A), "the same application: the pinned key").toBe(key);
  });

  it("rejudgeTentative passes over a bytes-only edit, a path no rule selects and an unpinned file", async () => {
    const { keys, key } = await pinned();
    write(DATA, "two\n");
    expect(keys.rejudgeTentative([DATA]), "the same key").toEqual([]);
    expect(keys.index.key(A)).toBe(key);
    mkdirSync(join(root, "elsewhere"));
    expect(keys.rejudgeTentative(["elsewhere"])).toEqual([]);
    keys.setClosure(STORED, true);
    rmSync(join(root, DATA));
    mkdirSync(join(root, DATA));
    expect(keys.rejudgeTentative([DATA]), "no tentative reader").toEqual([]);
  });
});
