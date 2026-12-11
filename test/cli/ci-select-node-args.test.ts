import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { bundleOf, type ProjectSpec, type SelectRepo, selectRepo } from "../ci/select-kit.js";
import { git } from "../shared/remote.js";

/*
 * Spec 018 D37, review 0.1.787 S1 (row 018-91): `--format args` for a
 * node-test plan is passed to `node --test` as it is, so each token must name
 * one file and nothing else. These tests run node's own test runner with the
 * printed tokens: a file whose name holds a glob character runs, and the
 * decoys an unescaped glob would also match do not. A path node cannot take
 * literally (a leading `-`, a backslash) makes the plan full instead.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const TOOLS: ProjectSpec = {
  project: "tools",
  runner: "node-test",
  patterns: { cwd: "tools", include: ["**/*.test.mjs"] },
};

/** A node:test file that prints its own name as a test name. */
const body = (name: string) =>
  `import { test } from "node:test";\ntest(${JSON.stringify(`ran ${name}`)}, () => {});\n`;

/** Files under `tools/` (named from it): those selected, then decoys the export proves passed. */
function repo(selected: readonly string[], decoys: readonly string[] = []) {
  const all = [...selected, ...decoys];
  const made = selectRepo(Object.fromEntries(all.map((n) => [`tools/${n}`, body(n)])));
  repos.push(made);
  made.pushMain();
  const files = all.map((n) => ({ project: "tools", path: `tools/${n}` }));
  made.publish(made.base, bundleOf([TOOLS], files));
  git(made.root, ["checkout", "-q", "-b", "pr"]);
  made.commit(Object.fromEntries(selected.map((n) => [`tools/${n}`, `${body(n)}// changed\n`])));
  return made;
}

/** The names of the tests `node --test` ran from `tokens`, in the project's cwd. */
function ranBy(root: string, tokens: readonly string[]): string[] {
  const tap = execFileSync(process.execPath, ["--test", "--test-reporter=tap", ...tokens], {
    cwd: join(root, "tools"),
    encoding: "utf8",
    timeout: 60_000,
  });
  return [...tap.matchAll(/^\s*ok \d+ - (ran .+)$/gm)].map((m) => m[1] ?? "").sort();
}

describe("squeal ci select --format args runs node --test on exactly the selected files", {
  timeout: 30_000,
}, () => {
  it.each([
    ["*", "a*b.test.mjs", ["aXb.test.mjs", "ab.test.mjs"]],
    ["?", "a?b.test.mjs", ["aXb.test.mjs"]],
    ["[ ]", "a[x]b.test.mjs", ["axb.test.mjs"]],
    ["{ }", "a{x}b.test.mjs", ["axb.test.mjs"]],
    ["a brace range", "a{1..2}b.test.mjs", ["a1b.test.mjs", "a2b.test.mjs"]],
    ["( )", "a(x)b.test.mjs", ["axb.test.mjs"]],
    ["an extglob", "a+(x)b.test.mjs", ["axb.test.mjs", "axxb.test.mjs"]],
    ["a leading !", "!x.test.mjs", ["x.test.mjs"]],
    ["several", "test/*?[]{}().test.mjs", ["test/z.test.mjs"]],
  ])("passes a path holding %s literally", async (_chars, name, decoys) => {
    const r = repo([name], decoys);
    const run = await r.select(["--runner", "node-test", "--format", "args", "-z"]);
    expect(run.code, run.err).toBe(0);
    const tokens = run.out.split("\0").filter((t) => t !== "");
    expect(tokens).toHaveLength(1);
    expect(ranBy(r.root, tokens)).toEqual([`ran ${name}`]);
  });

  it("passes several selected files at once, and none of the kept ones", async () => {
    const r = repo(["a*b.test.mjs", "t/c(d).test.mjs"], ["aXb.test.mjs", "kept.test.mjs"]);
    const run = await r.select(["--runner", "node-test", "--format", "args", "-z"]);
    expect(run.code, run.err).toBe(0);
    const tokens = run.out.split("\0").filter((t) => t !== "");
    expect(ranBy(r.root, tokens)).toEqual(["ran a*b.test.mjs", "ran t/c(d).test.mjs"]);
  });
});

describe("squeal ci select makes a node-test plan full when a path is no literal argument", {
  timeout: 30_000,
}, () => {
  it.each([
    ["a leading -", "-danger.test.mjs"],
    ["a backslash", "test/x\\y.test.mjs"],
    ["a brace list", "test/a{x,y}b.test.mjs"],
  ])("with %s", async (_what, name) => {
    const r = repo([name, "plain.test.mjs"], ["other.test.mjs"]);
    const plan = (await r.select(["--runner", "node-test"])).plan();
    expect(plan.full).toBe(true);
    expect(plan.projects[0]).toMatchObject({
      full: true,
      reasons: [`unsafe-path: tools/${name}`],
      kept: [],
    });
    expect(plan.projects[0]?.selected.map((f) => f.path)).toContain("tools/other.test.mjs");
    const args = await r.select(["--runner", "node-test", "--format", "args"]);
    expect(args.code).toBe(2);
    expect(args.out).toBe("");
    expect(args.err).toContain(`tools/${name} is no safe node-test argument`);
  });

  it("keeps a plan narrow for a - that does not lead the argument", async () => {
    const r = repo(["a-b.test.mjs", "test/-c.test.mjs"], ["other.test.mjs"]);
    const plan = (await r.select(["--runner", "node-test"])).plan();
    expect(plan.full).toBe(false);
    expect(plan.projects[0]?.selected.map((f) => f.path)).toEqual([
      "tools/a-b.test.mjs",
      "tools/test/-c.test.mjs",
    ]);
  });
});
