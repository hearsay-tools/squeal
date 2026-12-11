import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { configTriggerHash } from "../../src/core/ci/select-compare.js";
import type { CarryState, SelectPlan } from "../../src/core/ci/select-types.js";
import { git } from "../shared/remote.js";
import {
  bundleOf,
  type FileSpec,
  type ProjectSpec,
  type SelectRepo,
  selectRepo,
} from "./select-kit.js";

/*
 * Spec 018 D37 (row 018-91): which exports `ci select` takes. D14's ref
 * checks (named commit, first-parent line) with dirty exports accepted, the
 * 50-commit discovery walk, shallow history, the explicit target
 * environment, test-pattern fallbacks, and the union of a main export with
 * a carry export read through `carryState` (D40).
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const INPUTS = { "src/a.test.ts": ["fixtures/**"] };
const FILES = {
  "squeal.config.json": JSON.stringify({ inputs: INPUTS }),
  "vitest.config.ts": "v\n",
  "src/a.ts": "a\n",
  "src/a.test.ts": "t\n",
  "src/b.ts": "b\n",
  "src/b.test.ts": "t\n",
  "fixtures/x.txt": "x\n",
};
const UNIT: ProjectSpec = {
  project: "unit",
  patterns: { include: ["src/**/*.test.ts"] },
  descriptor: { files: [["vitest.config.ts", "h" as never]] },
};
const EXPORTED: FileSpec[] = [
  { path: "src/a.test.ts", reads: ["src/a.ts", "fixtures/x.txt"] },
  { path: "src/b.test.ts", reads: ["src/b.ts"] },
];

function mainRepo(extra: Record<string, string> = {}) {
  const repo = selectRepo({ ...FILES, ...extra });
  repos.push(repo);
  repo.pushMain();
  return repo;
}

function prRepo(projects: ProjectSpec[] = [UNIT], extra: Record<string, string> = {}) {
  const repo = mainRepo(extra);
  repo.publish(repo.base, bundleOf(projects, EXPORTED));
  git(repo.root, ["checkout", "-q", "-b", "pr"]);
  return repo;
}

const reasons = (plan: SelectPlan) =>
  Object.fromEntries(plan.projects.flatMap((p) => p.selected.map((f) => [f.path, f.reason])));

describe("ci select's export discovery and D14 checks (018 D37)", () => {
  it("takes the nearest local ref within 50 first parents, and none beyond", async () => {
    const repo = mainRepo();
    repo.publish(repo.base, bundleOf([UNIT], EXPORTED), "local");
    repo.commit({ "n.txt": "1\n" });
    repo.commit({ "n.txt": "2\n" });
    repo.pushMain();
    git(repo.root, ["checkout", "-q", "-b", "pr"]);
    repo.commit({ "src/b.ts": "b2\n" });
    const plan = (await repo.select([])).plan();
    expect(plan.exports).toMatchObject([{ commit: repo.base, distance: 2 }]);
    expect(reasons(plan)).toEqual({ "src/b.test.ts": "closure" });
    git(repo.root, ["checkout", "-q", "main"]);
    for (let i = 0; i < 48; i++) repo.commit({ "n.txt": `${i + 3}\n` });
    repo.pushMain();
    const far = (await repo.select([])).plan();
    expect(far.exports).toEqual([]);
    expect(far).toMatchObject({ full: true, reasons: ["no-export"] });
    expect(far.shards).toHaveLength(1);
  });

  it("refuses a ref whose export names another commit, or a commit off the base's first-parent line", async () => {
    const repo = prRepo();
    const side = repo.commit({ "src/b.ts": "side\n" });
    git(repo.root, ["push", "-q", "origin", "pr"]);
    repo.publish(repo.base, bundleOf([UNIT], EXPORTED, { header: { ...header(side) } }));
    repo.publish(side, bundleOf([UNIT], EXPORTED));
    let plan = (await repo.select([])).plan();
    expect(plan.exports[0]?.ignored).toContain("not of the commit the ref names");
    expect(plan.reasons).toEqual(["no-export"]);
    plan = (await repo.select(["--export", `refs/squeal/${side}`])).plan();
    expect(plan.exports[0]?.ignored).toBe("its commit is not on the base's first-parent line");
    expect(plan.full).toBe(true);
  });

  it("accepts a dirty export, and --export <sha> as that commit's results ref", async () => {
    const repo = mainRepo();
    repo.publish(
      repo.base,
      bundleOf([UNIT], EXPORTED, { header: { ...header(repo.base), dirty: true } }),
    );
    git(repo.root, ["checkout", "-q", "-b", "pr"]);
    repo.commit({ "src/a.ts": "a2\n" });
    const plan = (await repo.select(["--export", repo.base])).plan();
    expect(plan.exports).toMatchObject([{ source: `refs/squeal/${repo.base}`, distance: 0 }]);
    expect(plan.exports[0]?.ignored).toBeUndefined();
    expect(reasons(plan)).toEqual({ "src/a.test.ts": "closure" });
  });

  it("falls back to a full plan on shallow history", async () => {
    const repo = prRepo();
    repo.commit({ "src/a.ts": "a2\n" });
    git(repo.root, ["push", "-q", "origin", "pr"]);
    const shallow = join(repo.dir, "shallow");
    execFileSync("git", [
      "clone",
      "-q",
      "--depth",
      "1",
      "--no-single-branch",
      "-b",
      "pr",
      `file://${repo.remote}`,
      shallow,
    ]);
    git(shallow, ["remote", "set-head", "origin", "main"]);
    const run = await repo.select(["--to", "HEAD"], {});
    expect(run.plan().full).toBe(false);
    const plan = await selectIn(repo, shallow);
    expect(plan).toMatchObject({ full: true, reasons: ["shallow-history"] });
  });
});

describe("ci select's target environment (018 D37)", () => {
  it("checks the Node pin file by default and marks an export unchecked without one", async () => {
    const pinned = prRepo([UNIT], { ".node-version": "26.13.0\n" });
    pinned.commit({ "src/a.ts": "a2\n" });
    let plan = (await pinned.select([])).plan();
    expect(plan.exports[0]?.envUnchecked).toBeUndefined();
    expect(plan.full).toBe(false);
    const other = prRepo([UNIT], { ".nvmrc": "v22\n" });
    plan = (await other.select([])).plan();
    expect(plan).toMatchObject({ full: true, reasons: ["environment-mismatch"] });
    const bare = prRepo();
    plan = (await bare.select([])).plan();
    expect(plan.exports[0]?.envUnchecked).toBe(true);
    expect(plan.full).toBe(false);
  });

  it("takes --target-node, --target-platform, --target-arch and --match-runner-env, never the planner's own runtime unasked", async () => {
    const repo = prRepo();
    for (const args of [
      ["--target-node", "22"],
      ["--target-platform", "darwin"],
      ["--target-arch", "arm64"],
    ]) {
      const plan = (await repo.select(args)).plan();
      expect(plan.projects[0]).toMatchObject({ full: true, reasons: ["environment-mismatch"] });
    }
    expect(
      (await repo.select(["--target-node", "v26.13", "--target-platform", "linux"])).plan().full,
    ).toBe(false);
    const here: ProjectSpec = {
      ...UNIT,
      // The runtime's own Node, whichever runs this file: the test reads as no version-sensitive one.
      descriptor: {
        ...UNIT.descriptor,
        nodeVersion: runtimeNode(),
        platform: process.platform,
        arch: process.arch,
      },
    };
    repo.publish(repo.base, bundleOf([here], EXPORTED));
    expect((await repo.select(["--match-runner-env"])).plan().full).toBe(false);
    expect((await repo.select(["--match-runner-env", "--target-node", "1"])).plan().full).toBe(
      true,
    );
  });
});

describe("ci select's test-pattern fallbacks (018 D36, D37)", () => {
  it.each([
    ["no patterns", { project: "unit" }],
    [
      "unsupported patterns",
      { project: "unit", patterns: { include: ["src/**"], unsupported: true } },
    ],
    [
      "patterns that do not compile exactly",
      { project: "unit", patterns: { include: ["+(src)/**"] } },
    ],
  ])(
    "with %s, goes full whatever the diff, although the export left a test file out (018-99)",
    async (_, spec) => {
      // src/c.test.ts failed at the export commit: `ci export` leaves it out of testFiles, and
      // nothing else names it a test file; full tells the caller to run the runner's full command.
      const repo = prRepo([spec as ProjectSpec], { "src/c.test.ts": "t\n" });
      repo.commit({ "src/a.ts": "a2\n" });
      let plan = (await repo.select([])).plan();
      expect(plan.projects[0]).toMatchObject({ full: true, reasons: ["missing-test-patterns"] });
      expect(reasons(plan)).toEqual({
        "src/a.test.ts": "missing-test-patterns",
        "src/b.test.ts": "missing-test-patterns",
      });
      repo.commit({ "src/new.ts": "n\n" });
      plan = (await repo.select([])).plan();
      expect(plan).toMatchObject({ full: true, reasons: ["missing-test-patterns"] });
    },
  );

  it("narrows when one export records patterns and another does not, taking the files from the patterns (018-99)", async () => {
    const repo = prRepo([UNIT], { "src/c.test.ts": "t\n" });
    const bare = repo.exportFile(
      "bare.json.gz",
      repo.base,
      bundleOf([{ project: "unit" }], EXPORTED),
    );
    repo.commit({ "src/a.ts": "a2\n" });
    for (const order of [
      [repo.base, bare],
      [bare, repo.base],
    ]) {
      const plan = (await repo.select(order.flatMap((e) => ["--export", e]))).plan();
      expect(plan.full).toBe(false);
      expect(reasons(plan)).toEqual({
        "src/a.test.ts": "closure",
        "src/c.test.ts": "missing-from-export",
      });
    }
  });

  it("goes full when only a blocked export records patterns (review 0.1.792 N1)", async () => {
    // The older export's patterns name only a.test.ts; a lockfile change since blocks it, so
    // they need not describe today's test files. The newer export records none and left out
    // src/c.test.ts, which failed at its commit: nothing usable names c a test file.
    const narrow = { ...UNIT, patterns: { include: ["src/a.test.ts"] } };
    const repo = prRepo([narrow], { "src/c.test.ts": "t\n" });
    const mid = repo.commit({ "pnpm-lock.yaml": "lock: 2\n" });
    const bare = repo.exportFile("bare.json.gz", mid, bundleOf([{ project: "unit" }], EXPORTED));
    repo.commit({ "src/a.ts": "a2\n" });
    const plan = (await repo.select(["--export", repo.base, "--export", bare])).plan();
    expect(plan.projects[0]).toMatchObject({ full: true });
    expect(plan.projects[0]?.reasons).toContain("missing-test-patterns");
  });

  it("names a --project no export holds, full with no-export", async () => {
    const repo = prRepo();
    const plan = (await repo.select(["--project", "ghost"])).plan();
    expect(plan.projects).toEqual([
      expect.objectContaining({ project: "ghost", full: true, reasons: ["no-export"] }),
    ]);
    expect(plan.full).toBe(true);
  });
});

describe("ci select's multi-export union and carryState (018 D37 items 2 and 6)", () => {
  const GONE = "f".repeat(40);

  /** Push 1 changed `src/a.ts` and ran a; its carry export of a commit this clone lacks. */
  function pushes() {
    const repo = prRepo();
    const push1 = repo.commit({ "src/a.ts": "a2\n" });
    const blob = (path: string) => git(repo.root, ["rev-parse", `${push1}:${path}`]);
    const state: CarryState = {
      blobs: Object.fromEntries(
        ["src/a.test.ts", "src/a.ts", "fixtures/x.txt", "vitest.config.ts"].map((p) => [
          p,
          blob(p),
        ]),
      ),
      trees: {},
      triggers: {},
      configHash: configTriggerHash({ inputs: INPUTS }),
      policyInputs: INPUTS,
    };
    const carry = (withState: boolean) =>
      repo.exportFile(`carry-${withState}.json.gz`, GONE, {
        ...bundleOf([UNIT], [EXPORTED[0] as FileSpec]),
        header: { ...header(GONE), carry: true },
        ...(withState ? { carryState: state } : {}),
      } as never);
    repo.commit({ "src/b.ts": "b2\n" });
    return { repo, carry };
  }

  it("keeps a file either export proves unchanged", async () => {
    const { repo, carry } = pushes();
    const plan = (await repo.select(["--export", repo.base, "--export", carry(true)])).plan();
    expect(plan.exports[1]).toMatchObject({ commit: GONE, carry: true, viaCarryState: true });
    expect(reasons(plan)).toEqual({ "src/b.test.ts": "closure" });
    expect(plan.projects[0]?.kept).toEqual(["src/a.test.ts"]);
  });

  it("ignores a carry export with neither its commit nor carryState", async () => {
    const { repo, carry } = pushes();
    const plan = (await repo.select(["--export", repo.base, "--export", carry(false)])).plan();
    expect(plan.exports[1]?.ignored).toBe("export-commit-unavailable");
    expect(reasons(plan)).toEqual({ "src/a.test.ts": "closure", "src/b.test.ts": "closure" });
    expect(plan.full).toBe(false);
  });

  it("goes full on a non-carry export file whose commit is missing", async () => {
    const { repo } = pushes();
    const file = repo.exportFile("old.json.gz", GONE, bundleOf([UNIT], EXPORTED));
    const plan = (await repo.select(["--export", file])).plan();
    expect(plan).toMatchObject({ full: true, reasons: ["shallow-history"] });
  });

  it("invalidates a listing through carryState's tree id at any depth, and treats an unnamed path as changed", async () => {
    const repo = prRepo([UNIT], { "src/data/one.json": "1\n", "src/c.test.ts": "t\n" });
    const push1 = repo.commit({ "src/a.ts": "a2\n" });
    const id = (path: string) => git(repo.root, ["rev-parse", `${push1}:${path}`]);
    const state: CarryState = {
      blobs: { "src/c.test.ts": id("src/c.test.ts"), "vitest.config.ts": id("vitest.config.ts") },
      trees: { "src/data/": id("src/data") },
      triggers: {},
      configHash: configTriggerHash({ inputs: INPUTS }),
      policyInputs: INPUTS,
    };
    const file = repo.exportFile("carry.json.gz", GONE, {
      ...bundleOf([UNIT], [{ path: "src/c.test.ts", observed: { observed: ["src/data/"] } }]),
      header: { ...header(GONE), carry: true },
      carryState: state,
    } as never);
    repo.commit({ "src/b.ts": "b2\n" });
    let plan = (await repo.select(["--export", file])).plan();
    expect(plan.projects[0]?.kept).toEqual(["src/c.test.ts"]);
    expect(reasons(plan)).toEqual({
      "src/a.test.ts": "missing-from-export",
      "src/b.test.ts": "missing-from-export",
    });
    repo.commit({ "src/data/new/deep/x.ts": "x\n" });
    plan = (await repo.select(["--export", file])).plan();
    expect(reasons(plan)["src/c.test.ts"]).toBe("listing");
  });

  it("goes full through carryState when a trigger file appears or the config changes", async () => {
    const { repo, carry } = pushes();
    const file = carry(true);
    repo.commit({ "deep/uv.lock": "u\n" });
    let plan = (await repo.select(["--export", file])).plan();
    expect(plan.reasons).toEqual(["global-trigger: deep/uv.lock"]);
    git(repo.root, ["reset", "-q", "--hard", "HEAD~1"]);
    repo.commit({ "squeal.config.json": JSON.stringify({ inputs: INPUTS, observe: {} }) });
    plan = (await repo.select(["--export", file])).plan();
    expect(plan.reasons).toEqual(["global-trigger: squeal.config.json"]);
  });
});

function runtimeNode(): string {
  return execFileSync(process.execPath, ["--version"], { encoding: "utf8" }).trim();
}

function header(commit: string) {
  return {
    squealVersion: "0.0.0",
    keyFormat: 1,
    commit,
    dirty: false,
    createdAt: 1_762_000_000_000,
    source: { kind: "local" as const },
  };
}

async function selectIn(repo: SelectRepo, root: string): Promise<SelectPlan> {
  const { ciCommand } = await import("../../src/cli/ci.js");
  let out = "";
  const io = {
    stdout: (t: string) => {
      out += t;
    },
    stderr: () => {},
    cwd: root,
    env: { ...process.env, GITHUB_BASE_REF: undefined },
  };
  expect(await ciCommand(["select"], io)).toBe(0);
  void repo;
  return JSON.parse(out) as SelectPlan;
}
