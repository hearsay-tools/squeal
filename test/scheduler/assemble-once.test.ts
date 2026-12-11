import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { readHead } from "../../src/core/daemon-loop/head.js";
import { createFsHasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { WorktreeKeys } from "../../src/core/scheduler/keying.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerClosure, RunnerEnvironment } from "../../src/core/types/runner.js";
import type { Store } from "../../src/core/types/store.js";
import { git } from "../hash/git-repo.js";

/*
 * Row 025-50 (spec 025 D14): a closure whose inputs (the runner's paths,
 * the declared inputs, the observed set, the project's environment, the
 * runtime files) equal those of the closure the index holds is not
 * assembled again. A dormant start with listing sets each stored closure
 * three times (`deferredStart`, `setEnvironments`' re-observe,
 * `dormantLookup`); it assembles each once, to the closures and keys a
 * normal start gives.
 */

const ID = "0123456789abcdef" as WorktreeId;
const A: TestFileRef = { project: "", path: "test/a.test.ts" };
const B: TestFileRef = { project: "", path: "test/b.test.ts" };
const FILES: Record<string, string> = {
  "vitest.config.ts": "export default {};\n",
  "test/a.test.ts": "import '../src/core';\n",
  "test/b.test.ts": "import '../src/other';\n",
  "src/core.ts": "export const core = 1;\n",
  "src/other.ts": "export const other = 1;\n",
  "src/extra.ts": "export const extra = 1;\n",
  "docs/spec.md": "# spec\n",
  "data.json": "{}\n",
};
/** What the store holds for each file: a closure from an earlier daemon. */
const STORED: readonly RunnerClosure[] = [
  { testFile: A, paths: ["test/a.test.ts", "src/core.ts", ".venv/lib/site.py"] },
  { testFile: B, paths: ["test/b.test.ts", "src/other.ts"] },
];

const environment = (observedLoads = false): RunnerEnvironment => ({
  project: "",
  runnerName: "vitest",
  runnerVersion: "5.0.3",
  adapterVersion: "7",
  resolvedConfig: JSON.stringify({ root: "<root>" }),
  files: ["vitest.config.ts"],
  ...(observedLoads ? { observedLoads } : {}),
});

let root: string;
let store: Store;

async function worktree(policy: Partial<Policy> = {}): Promise<WorktreeKeys> {
  const keys = new WorktreeKeys({
    root,
    worktreeId: ID,
    store,
    hasher: createFsHasher(root, "sha1"),
    objectFormat: "sha1",
    policy: { ...DEFAULT_POLICY, ...policy },
    squealVersion: "0.0.0-test",
    onExtraFiles: () => {},
    now: () => Date.now(),
  });
  await keys.bootstrap(() => readHead(root));
  return keys;
}

/** Each file's closure paths and key. */
function state(keys: WorktreeKeys) {
  return [A, B].map((ref) => ({
    path: ref.path,
    closure: keys.index.closure(ref)?.paths,
    key: keys.index.key(ref),
  }));
}

/** `deferredStart`, then `dormantLookup`'s environments and stored closures (bootstrap.ts). */
async function dormantWithListing(keys: WorktreeKeys): Promise<void> {
  for (const stored of STORED) keys.setClosure(stored, true);
  await keys.setEnvironments([environment()]);
  for (const stored of STORED) keys.setClosure({ ...stored, paths: [...stored.paths] }, true);
  await keys.trackUntracked();
}

/** `scan`'s order: the environments, then each proven stored closure. */
async function normalStart(keys: WorktreeKeys): Promise<void> {
  await keys.setEnvironments([environment()]);
  for (const stored of STORED) keys.setClosure(stored, true);
  await keys.trackUntracked();
}

beforeEach(() => {
  root = realpathSync(mkdtempSync(join(tmpdir(), "sq-025-50-")));
  for (const [path, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "fixture"]);
  const opened = openStore(join(root, ".git"), { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
  store = opened;
});

afterEach(() => {
  store.close();
  rmSync(root, { recursive: true, force: true });
});

describe("each closure assembled once per start (row 025-50)", () => {
  it("a dormant start with listing assembles each file once, to a normal start's closures and keys", async () => {
    const dormant = await worktree();
    await dormantWithListing(dormant);
    expect(dormant.assemblies, "one assembly per file").toBe(STORED.length);

    const normal = await worktree();
    await normalStart(normal);
    expect(normal.assemblies).toBe(STORED.length);

    expect(state(dormant)).toEqual(state(normal));
    expect(
      state(dormant).every((s) => s.key !== null),
      "every file keyed",
    ).toBe(true);
    expect(dormant.index.closure(A)?.paths, "the artifact left out").not.toContain(
      ".venv/lib/site.py",
    );
  });

  it("an edit that lands between the start's sets keys as a normal start after it does", async () => {
    const dormant = await worktree();
    for (const stored of STORED) dormant.setClosure(stored, true);
    await dormant.setEnvironments([environment()]);
    const before = dormant.index.key(A);
    writeFileSync(join(root, "src/core.ts"), "export const core = 2;\n");
    const paths = await statCandidates(["src/core.ts"], createFsHasher(root, "sha1"));
    await dormant.reconcile({ trigger: "watch", paths }, () => readHead(root));
    for (const stored of STORED) dormant.setClosure({ ...stored, paths: [...stored.paths] }, true);
    await dormant.trackUntracked();
    expect(dormant.assemblies).toBe(STORED.length);
    expect(dormant.index.key(A), "the edit moved A's key").not.toBe(before);

    const normal = await worktree();
    await normalStart(normal);
    expect(state(dormant)).toEqual(state(normal));
  });

  it("a runner's closure with other paths is assembled again", async () => {
    const keys = await worktree();
    await normalStart(keys);
    const before = keys.assemblies;
    keys.setClosure({ testFile: A, paths: ["test/a.test.ts", "src/core.ts", "src/extra.ts"] });
    expect(keys.assemblies).toBe(before + 1);
    expect(keys.index.closure(A)?.paths).toContain("src/extra.ts");
  });

  it("a grown observed set is assembled again", async () => {
    const keys = await worktree();
    await normalStart(keys);
    const before = keys.assemblies;
    const key = keys.index.key(A);
    keys.addObserved(A, ["src/extra.ts"]);
    expect(keys.assemblies).toBe(before + 1);
    expect(keys.index.closure(A)?.paths).toContain("src/extra.ts");
    await keys.trackUntracked();
    expect(keys.index.key(A)).not.toBe(key);
  });

  it("an environment whose observed loads key its files assembles them again", async () => {
    const keys = await worktree({ observe: { runtimeInputs: false } });
    await keys.setEnvironments([environment(false)]);
    for (const stored of STORED) keys.setClosure(stored, true);
    keys.addObserved(A, ["src/extra.ts"]);
    expect(keys.index.closure(A)?.paths, "not observed yet").not.toContain("src/extra.ts");
    const before = keys.assemblies;

    await keys.setEnvironments([environment(true)]);
    expect(keys.assemblies, "A, whose observed paths key it now; B observed none").toBe(before + 1);
    expect(keys.index.closure(A)?.paths).toContain("src/extra.ts");

    // The same environment read again assembles nothing.
    await keys.setEnvironments([environment(true)]);
    expect(keys.assemblies).toBe(before + 1);
  });

  it("new declared inputs are assembled again", async () => {
    const keys = await worktree();
    await normalStart(keys);
    const before = keys.assemblies;
    keys.setPolicy({
      ...DEFAULT_POLICY,
      inputs: { "test/a.test.ts": ["docs/**"] },
    });
    expect(keys.assemblies).toBeGreaterThan(before);
    expect(keys.index.closure(A)?.paths).toContain("docs/spec.md");
    expect(keys.index.closure(B)?.paths).not.toContain("docs/spec.md");
  });

  it("a runtime-selected file is assembled at every set: its runtime files are read from disk", async () => {
    const keys = await worktree({
      runtimeFiles: [{ project: "", tests: ["test/a.test.ts"], paths: ["data.json"] }],
    });
    await normalStart(keys);
    const before = keys.assemblies;
    keys.setClosure(STORED[0] as RunnerClosure, true);
    keys.setClosure(STORED[1] as RunnerClosure, true);
    expect(keys.assemblies, "A again, B skipped").toBe(before + 1);
  });

  it("a skipped assembly reads a path the stat cache tracked since, as the set did", async () => {
    const keys = await worktree();
    writeFileSync(join(root, "src/late.ts"), "export const late = 1;\n");
    await keys.setEnvironments([environment()]);
    const closure: RunnerClosure = { testFile: A, paths: ["test/a.test.ts", "src/late.ts"] };
    keys.setClosure(closure);
    expect(keys.index.key(A), "untracked: no key").toBeNull();
    await keys.track(["src/late.ts"]);

    const before = keys.assemblies;
    keys.setClosure({ ...closure, paths: [...closure.paths] });
    expect(keys.assemblies, "skipped").toBe(before);
    expect(keys.index.key(A), "keyed with the tracked path").not.toBeNull();
  });

  it("a removed file is assembled again when it comes back", async () => {
    const keys = await worktree();
    await normalStart(keys);
    keys.removeTestFile(A);
    const before = keys.assemblies;
    keys.setClosure(STORED[0] as RunnerClosure, true);
    expect(keys.assemblies).toBe(before + 1);
    expect(keys.index.key(A)).not.toBeNull();
  });
});
