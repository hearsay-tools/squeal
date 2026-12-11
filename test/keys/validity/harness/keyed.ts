import { join } from "node:path";
import { loadPolicy } from "../../../../src/core/daemon/policy.js";
import { readHead } from "../../../../src/core/daemon-loop/head.js";
import { createFsHasher } from "../../../../src/core/hash/hasher.js";
import { WorktreeKeys } from "../../../../src/core/scheduler/keying.js";
import type { WorktreeId } from "../../../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../../../src/core/types/keys.js";
import type { RunnerEnvironment, RunnerPackages } from "../../../../src/core/types/runner.js";
import { git, scratchStore, writeTree } from "./shared.js";

/*
 * A test file keyed over an install as a daemon keys it (task 011-85 R4):
 * the tree's `WorktreeKeys` reads the installed lockfile and the runner's
 * environment, whose packages are scoped, and the file's closure imports
 * `child_process`, so its segment is the whole fingerprint, or the packages
 * a case gives it (task 011-162 R3). `absent` are closure paths with no
 * file (task 011-158).
 */

const ENVIRONMENT: RunnerEnvironment = {
  project: "",
  runnerName: "validity",
  runnerVersion: "1",
  adapterVersion: "1",
  resolvedConfig: "{}",
  files: [],
  packages: { imports: [], builtins: [] },
};

export interface Keyed {
  readonly key: CheckKey;
  readonly keys: WorktreeKeys;
  close(): void;
}

/** `testFile`'s key in a fixture worktree at `root` with `installed` written after the commit. */
export async function keyedOver(
  testFile: TestFileRef,
  installed: Readonly<Record<string, string>>,
  root: string,
  absent: readonly string[] = [],
  packages: RunnerPackages = { imports: [], builtins: ["child_process"] },
): Promise<Keyed> {
  writeTree(root, { ".gitignore": "node_modules/\n", [testFile.path]: "// a test\n" });
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "fixture"]);
  writeTree(root, installed);
  const store = scratchStore(join(root, ".git"));
  try {
    const keys = new WorktreeKeys({
      root,
      worktreeId: "validity-keyed" as WorktreeId,
      store,
      hasher: createFsHasher(root, "sha1"),
      objectFormat: "sha1",
      policy: loadPolicy(root).policy,
      squealVersion: "0.0.0-validity",
      env: {},
      onExtraFiles: () => {},
      now: () => Date.now(),
    });
    await keys.bootstrap(() => readHead(root));
    await keys.setEnvironments([ENVIRONMENT]);
    // Row 025-49 repair (review 0.1.785 B1): runs the walk view's getter of the installed
    // fingerprint. Not recorded: it changes no key, and a release without it would differ.
    keys.installedOf?.(ENVIRONMENT.project);
    keys.setClosure({ testFile, paths: [testFile.path, ...absent], packages });
    // An absent path is untracked until hashed as absent, as a daemon tracks it.
    await keys.trackUntracked();
    const key = keys.index.key(testFile);
    if (key === null) throw new Error(`${testFile.path} has no key`);
    return { key, keys, close: () => store.close() };
  } catch (error) {
    store.close();
    throw error;
  }
}
