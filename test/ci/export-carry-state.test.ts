import { afterEach, describe, expect, it } from "vitest";
import { carryStateOf } from "../../src/core/ci/export-carry-state.js";
import { configTriggerHash } from "../../src/core/ci/select-compare.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { git } from "../shared/remote.js";
import { exportWithState, fullBundle, nextPush, treeHere } from "./carry-kit.js";
import { bundleOf, type SelectRepo, selectRepo, TESTS } from "./select-kit.js";

/*
 * Spec 018 D40 item 1, D37 item 2 (row 018-93): the `carryState` `ci
 * export` records, and `ci select` (row 018-91) comparing an export through
 * it once the export's commit is gone: blobs with `null` for absent paths,
 * trees for listings at any depth, the trigger map at any depth, the
 * config hash and `inputs`.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const CONFIG = {
  inputs: { "test/c.test.ts": ["fixtures/**", "!fixtures/skip/**"] },
  coverage: { enabled: false },
};

const FILES = {
  "squeal.config.json": JSON.stringify(CONFIG),
  "vitest.config.ts": "export default {};\n",
  "src/a.ts": "export const a = 1;\n",
  "test/a.test.ts": "a\n",
  "test/b.test.ts": "b\n",
  "test/c.test.ts": "c\n",
  "data/x/y.txt": "y\n",
  "fixtures/f.txt": "f\n",
  "fixtures/skip/s.txt": "s\n",
  "pnpm-lock.yaml": "lock\n",
  "packages/p/.nvmrc": "26\n",
};

/** a reads `src/a.ts` and `missing.ts` (absent); b lists `data/`; c has declared inputs. */
const PUSH1: Partial<ResultsBundle> = bundleOf(
  [{ project: "unit", patterns: TESTS, descriptor: { files: [["vitest.config.ts", "h"]] } }],
  [
    { path: "test/a.test.ts", reads: ["src/a.ts", "missing.ts"] },
    { path: "test/b.test.ts", observed: { observed: ["data/"] } },
    { path: "test/c.test.ts" },
  ],
);

function repoOf(): SelectRepo {
  const repo = selectRepo(FILES);
  repos.push(repo);
  return repo;
}

describe("ci export's carryState (018 D40)", () => {
  it("holds every tracked blob, null for absent referenced paths, listings, triggers, config", async () => {
    const repo = repoOf();
    const head = git(repo.root, ["rev-parse", "HEAD"]);
    const state = carryStateOf(fullBundle(head, PUSH1), await treeHere(repo.root));
    if (typeof state === "string") throw new Error(state);
    const blob = (path: string) => git(repo.root, ["rev-parse", `HEAD:${path}`]);
    expect(Object.keys(state.blobs)).toEqual([...Object.keys(FILES), "missing.ts"].sort());
    expect(state.blobs["src/a.ts"]).toBe(blob("src/a.ts"));
    expect(state.blobs["fixtures/skip/s.txt"]).toBe(blob("fixtures/skip/s.txt"));
    expect(state.blobs["missing.ts"]).toBeNull();
    expect(state.trees).toEqual({
      "./": git(repo.root, ["rev-parse", "HEAD^{tree}"]),
      "data/": blob("data"),
    });
    expect(state.triggers).toEqual({
      "packages/p/.nvmrc": blob("packages/p/.nvmrc"),
      "pnpm-lock.yaml": blob("pnpm-lock.yaml"),
    });
    expect(state.configHash).toBe(configTriggerHash(CONFIG));
    expect(state.policyInputs).toEqual(CONFIG.inputs);
    expect(JSON.stringify(state)).not.toContain("/tmp");
  });

  it("refuses a config whose inputs do not load", async () => {
    const repo = repoOf();
    repo.commit({ "squeal.config.json": JSON.stringify({ inputs: { "test/**": [7] } }) });
    const head = git(repo.root, ["rev-parse", "HEAD"]);
    const state = carryStateOf(fullBundle(head, PUSH1), await treeHere(repo.root));
    expect(state).toContain('"inputs"');
  });

  const ALL = ["test/a.test.ts", "test/b.test.ts", "test/c.test.ts"];
  it.each<[string, Record<string, string | null>, { kept?: string[]; full?: string }]>([
    ["nothing changed", { "README.md": "r\n" }, { kept: ALL }],
    [
      "an absent read appears",
      { "missing.ts": "m\n" },
      { kept: ["test/b.test.ts", "test/c.test.ts"] },
    ],
    [
      "a read changes",
      { "src/a.ts": "export const a = 2;\n" },
      { kept: ["test/b.test.ts", "test/c.test.ts"] },
    ],
    [
      "a file appears deep below a listing",
      { "data/x/new/z.txt": "z\n" },
      { kept: ["test/a.test.ts", "test/c.test.ts"] },
    ],
    [
      "a declared input changes",
      { "fixtures/f.txt": "g\n" },
      { kept: ["test/a.test.ts", "test/b.test.ts"] },
    ],
    ["a negated declared input changes", { "fixtures/skip/s.txt": "t\n" }, { kept: ALL }],
    [
      "inputs change",
      {
        "squeal.config.json": JSON.stringify({
          ...CONFIG,
          inputs: { "test/c.test.ts": ["fixtures/**"] },
        }),
      },
      { kept: ["test/a.test.ts", "test/b.test.ts"] },
    ],
    [
      "a lockfile appears deep",
      { "packages/q/yarn.lock": "y\n" },
      { full: "global-trigger: packages/q/yarn.lock" },
    ],
    [
      "a toolchain file goes",
      { "packages/p/.nvmrc": null },
      { full: "global-trigger: packages/p/.nvmrc" },
    ],
    [
      "a config key outside inputs changes",
      { "squeal.config.json": JSON.stringify({ ...CONFIG, shared: { ref: "refs/x" } }) },
      { full: "global-trigger: squeal.config.json" },
    ],
    [
      "only coverage changes",
      { "squeal.config.json": JSON.stringify({ ...CONFIG, coverage: { enabled: true } }) },
      { kept: ALL },
    ],
    ["the runner file changes", { "vitest.config.ts": "export default { a: 1 };\n" }, { kept: [] }],
  ])("ci select through it, push 1's commit gone: %s", async (_name, changes, expected) => {
    const repo = repoOf();
    const file = await exportWithState(repo, "push1.json.gz", PUSH1);
    nextPush(repo, changes);
    const run = await repo.select(["--export", file, "--format", "json"]);
    expect(run.code, run.err).toBe(0);
    const plan = run.plan();
    expect(plan.exports[0]).toMatchObject({ carry: true, viaCarryState: true });
    expect(plan.exports[0]?.ignored).toBeUndefined();
    const unit = plan.projects.find((p) => p.project === "unit");
    if (expected.full !== undefined) {
      expect(unit?.full).toBe(true);
      expect(unit?.reasons).toContain(expected.full);
    } else {
      expect(unit?.full).toBe(false);
      expect(unit?.kept).toEqual(expected.kept);
    }
  });
});
