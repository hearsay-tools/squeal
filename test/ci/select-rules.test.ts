import { afterEach, describe, expect, it } from "vitest";
import type { SelectPlan } from "../../src/core/ci/select-types.js";
import { git, untouched } from "../shared/remote.js";
import {
  bundleOf,
  type FileSpec,
  type ProjectSpec,
  type SelectRepo,
  selectRepo,
} from "./select-kit.js";

/*
 * Spec 018 D37 (row 018-91): `ci select`'s keep rule in a scratch git
 * repository with a published main export: modified, deleted, renamed and
 * added files, deep and root listings, declared inputs with D35 negations
 * and map-key changes, runner files, and the whole-run triggers.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const FILES = {
  "squeal.config.json": JSON.stringify({
    inputs: { "src/a.test.ts": ["fixtures/**", "!fixtures/skip/**"] },
  }),
  "vitest.config.ts": "export default {}\n",
  "src/a.ts": "a\n",
  "src/a.test.ts": "t\n",
  "src/b.ts": "b\n",
  "src/b.test.ts": "t\n",
  "src/data/one.json": "1\n",
  "src/c.test.ts": "t\n",
  "fixtures/x.txt": "x\n",
  "fixtures/skip/y.txt": "y\n",
};

const UNIT: ProjectSpec = {
  project: "unit",
  patterns: { include: ["src/**/*.test.ts"] },
  descriptor: { files: [["vitest.config.ts", "h" as never]] },
};

const EXPORTED: FileSpec[] = [
  { path: "src/a.test.ts", reads: ["src/a.ts", "fixtures/x.txt"], ms: 300 },
  { path: "src/b.test.ts", reads: ["src/b.ts"], ms: 200 },
  { path: "src/c.test.ts", observed: { observed: ["src/data/"] }, ms: 100 },
];

/** Main with its export on the remote, and a `pr` branch checked out. */
function prRepo(projects: ProjectSpec[] = [UNIT], files: FileSpec[] = EXPORTED, extra = {}) {
  const repo = selectRepo({ ...FILES, ...extra });
  repos.push(repo);
  repo.pushMain();
  repo.publish(repo.base, bundleOf(projects, files));
  git(repo.root, ["checkout", "-q", "-b", "pr"]);
  return repo;
}

const reasons = (plan: SelectPlan) =>
  Object.fromEntries(plan.projects.flatMap((p) => p.selected.map((f) => [f.path, f.reason])));
const kept = (plan: SelectPlan) => plan.projects.flatMap((p) => p.kept);

describe("ci select's keep rule (018 D37 item 4)", () => {
  it("keeps files whose reads are unchanged, from the nearest export on the remote, writing nothing", async () => {
    const repo = prRepo();
    repo.commit({ "src/a.ts": "a2\n" });
    const before = untouched(repo.root);
    const run = await repo.select([]);
    expect(run.code).toBe(0);
    const plan = run.plan();
    expect(plan.exports).toMatchObject([
      { commit: repo.base, source: `refs/squeal/${repo.base}`, distance: 0 },
    ]);
    expect(reasons(plan)).toEqual({ "src/a.test.ts": "closure" });
    expect(kept(plan)).toEqual(["src/b.test.ts", "src/c.test.ts"]);
    expect(plan.full).toBe(false);
    expect(untouched(repo.root)).toBe(before);
  });

  it("drops deleted files, selects a renamed or added test file as new", async () => {
    const repo = prRepo();
    git(repo.root, ["mv", "src/b.test.ts", "src/b2.test.ts"]);
    repo.commit({ "src/e.test.ts": "t\n" });
    const plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({ "src/b2.test.ts": "new-file", "src/e.test.ts": "new-file" });
    expect(kept(plan)).toEqual(["src/a.test.ts", "src/c.test.ts"]);
  });

  it("invalidates a listing by an add at any depth below it, and the root listing by any add", async () => {
    const repo = prRepo(
      [UNIT],
      [...EXPORTED, { path: "src/d.test.ts", observed: { observedDirect: ["./"] } }],
      { "src/d.test.ts": "t\n" },
    );
    repo.commit({ "src/data/new/deep/x.ts": "x\n" });
    let plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({ "src/c.test.ts": "listing", "src/d.test.ts": "listing" });
    git(repo.root, ["reset", "-q", "--hard", repo.base]);
    repo.commit({ "src/data/one.json": "2\n" });
    plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({});
    repo.commit({ "other/z.md": "z\n" });
    plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({ "src/d.test.ts": "listing" });
  });

  it("selects by declared inputs per rule, honouring negations", async () => {
    const repo = prRepo();
    repo.commit({ "fixtures/skip/y.txt": "y2\n" });
    expect(reasons((await repo.select([])).plan())).toEqual({});
    repo.commit({ "fixtures/new.txt": "n\n" });
    expect(reasons((await repo.select([])).plan())).toEqual({ "src/a.test.ts": "declared-input" });
  });

  it("selects the files whose applicable rule lists changed: a key renamed, removed or a glob reordered", async () => {
    const repo = prRepo();
    const config = (inputs: unknown) => ({ "squeal.config.json": JSON.stringify({ inputs }) });
    repo.commit(config({ "src/*.test.ts": ["fixtures/**", "!fixtures/skip/**"] }));
    let plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({
      "src/b.test.ts": "declared-input",
      "src/c.test.ts": "declared-input",
    });
    repo.commit(config({ "src/a.test.ts": ["!fixtures/skip/**", "fixtures/**"] }));
    plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({ "src/a.test.ts": "declared-input" });
    repo.commit(config({}));
    plan = (await repo.select([])).plan();
    expect(reasons(plan)).toEqual({ "src/a.test.ts": "declared-input" });
    expect(plan.full).toBe(false);
  });

  it("selects every file of a project whose runner file or start-up path changed", async () => {
    const repo = prRepo();
    repo.commit({ "vitest.config.ts": "export default { x: 1 }\n" });
    let plan = (await repo.select([])).plan();
    expect(Object.values(reasons(plan))).toEqual(["runner-file", "runner-file", "runner-file"]);
    const startup = prRepo([UNIT], EXPORTED);
    startup.publish(
      startup.base,
      bundleOf([UNIT], EXPORTED, { observedStartup: [{ project: "unit", paths: ["setup/"] }] }),
    );
    startup.commit({ "setup/new.ts": "s\n" });
    plan = (await startup.select([])).plan();
    expect(Object.values(reasons(plan))).toEqual(["runner-file", "runner-file", "runner-file"]);
  });
});

describe("ci select's whole-run triggers (018 D37 item 1)", () => {
  it.each([
    ["packages/x/pnpm-lock.yaml", "global-trigger: packages/x/pnpm-lock.yaml"],
    ["deep/er/.node-version", "global-trigger: deep/er/.node-version"],
    ["py/requirements-dev.txt", "global-trigger: py/requirements-dev.txt"],
  ])("goes full on %s at any depth", async (path, reason) => {
    const repo = prRepo();
    repo.commit({ [path]: "x\n" });
    const plan = (await repo.select([])).plan();
    expect(plan.full).toBe(true);
    expect(plan.reasons).toEqual([reason]);
    expect(plan.projects[0]).toMatchObject({ full: true, kept: [], keptCount: 0 });
    expect(Object.values(reasons(plan))).toEqual([
      "global-trigger",
      "global-trigger",
      "global-trigger",
    ]);
  });

  it("goes full on squeal.config.json outside inputs, coverage, lint, complexity and ci.proof only", async () => {
    const repo = prRepo();
    const inputs = JSON.parse(FILES["squeal.config.json"]).inputs;
    repo.commit({
      "squeal.config.json": JSON.stringify({
        inputs,
        lint: { x: 1 },
        ci: { proof: { ignore: ["docs/**"] } },
      }),
    });
    expect((await repo.select([])).plan().full).toBe(false);
    repo.commit({ "squeal.config.json": JSON.stringify({ inputs, env: { allowlist: ["X"] } }) });
    const plan = (await repo.select([])).plan();
    expect(plan.full).toBe(true);
    expect(plan.reasons).toEqual(["global-trigger: squeal.config.json"]);
  });

  it("goes full on a new Vitest project, with a nonzero shard count", async () => {
    for (const path of ["packages/new/vitest.config.mts", "packages/web/src/x.ts"]) {
      const repo = prRepo([{ ...UNIT }], EXPORTED);
      repo.publish(
        repo.base,
        bundleOf([UNIT], EXPORTED, { projectDiscovery: { vitest: ["packages/*"] } }),
      );
      repo.commit({ [path]: "x\n" });
      const run = await repo.select(["--target-seconds", "60", "--max-shards", "3"]);
      const plan = run.plan();
      expect(plan.full).toBe(true);
      expect(plan.reasons).toEqual([`new-project: ${path}`]);
      expect(plan.shards).toHaveLength(3);
    }
  });

  it("keeps narrowing when an added path lies in an exported project's directory", async () => {
    const web: ProjectSpec = {
      project: "web",
      patterns: { cwd: "packages/web", include: ["**/*.test.ts"] },
    };
    const repo = prRepo([UNIT, web], EXPORTED, { "packages/web/a.test.ts": "t\n" });
    repo.publish(
      repo.base,
      bundleOf([UNIT, web], [...EXPORTED, { project: "web", path: "packages/web/a.test.ts" }], {
        projectDiscovery: { vitest: ["packages/*"] },
      }),
    );
    repo.commit({ "packages/web/src/x.ts": "x\n" });
    const plan = (await repo.select([])).plan();
    expect(plan.full).toBe(false);
    expect(reasons(plan)).toEqual({});
  });
});
