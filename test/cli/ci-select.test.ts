import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { main } from "../../src/cli/main.js";
import {
  bundleOf,
  type FileSpec,
  type ProjectSpec,
  type SelectRepo,
  selectRepo,
} from "../ci/select-kit.js";
import { git } from "../shared/remote.js";

/*
 * Spec 018 D37, D38 (row 018-91): `squeal ci select`'s command line: usage
 * errors exit 2, a sharded plan over two runners exits 2, `--github-output`
 * writes compact keys only, `--format list` and `args` per runner, `--shard`
 * and `--out`. `test/ci/select-*.test.ts` test the rule.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const PROJECTS: ProjectSpec[] = [
  { project: "unit", patterns: { include: ["src/**/*.test.ts"] } },
  {
    project: "tools",
    runner: "node-test",
    patterns: { cwd: "tools", include: ["test/**/*.test.mjs"] },
  },
  { project: "py", runner: "pytest", patterns: { include: ["py/**/test_*.py"] } },
  { project: "js", runner: "jest", patterns: { include: ["js/**/*.spec.js"] } },
];
const SOURCES: Record<string, string> = {
  "src/a.test.ts": "t",
  "src/b.test.ts": "t",
  "src/c.test.ts": "t",
  "tools/test/x*y.test.mjs": "t",
  "tools/test/plain.test.mjs": "t",
  "py/test_a.py": "t",
  "py/test_[b].py": "t",
  "js/a.spec.js": "t",
};
const FILES: FileSpec[] = [
  { path: "src/a.test.ts", ms: 500 },
  { path: "src/b.test.ts", ms: 300 },
  { path: "src/c.test.ts", ms: 200 },
  { project: "tools", path: "tools/test/x*y.test.mjs" },
  { project: "tools", path: "tools/test/plain.test.mjs" },
  { project: "py", path: "py/test_a.py" },
  { project: "py", path: "py/test_[b].py" },
  { project: "js", path: "js/a.spec.js" },
];

/** Every exported file selected: an export of a commit whose test files all changed since. */
function repo() {
  const made = selectRepo(SOURCES);
  repos.push(made);
  made.pushMain();
  made.publish(made.base, bundleOf(PROJECTS, FILES));
  git(made.root, ["checkout", "-q", "-b", "pr"]);
  made.commit(Object.fromEntries(Object.keys(SOURCES).map((p) => [p, "changed"])));
  return made;
}

describe("squeal ci select's usage (018 D37)", () => {
  it.each([
    [["--shards", "2", "--target-seconds", "9"], "exclude each other"],
    [["--max-shards", "2"], "--max-shards needs --target-seconds"],
    [["--shards", "0"], "--shards takes a whole number"],
    [["--target-seconds", "-1"], "--target-seconds takes a number above 0"],
    [["--shard", "3/2"], "--shard 3/2"],
    [["--shard", "1/2", "--shards", "3"], "disagrees with --shards 3"],
    [["--format", "yaml"], "--format yaml"],
    [["-z"], "-z needs --format list or args"],
    [["--relative-to-cwd", "--format", "args"], "--relative-to-cwd needs --format list"],
    [["--runner", "vitest", "--format", "args"], "--format args refuses vitest"],
    [["--to", "a", "--to", "b"], "--to is given more than once"],
    [["--keep", "3"], 'unknown argument "--keep"'],
  ])("exits 2 for %j", async (args, text) => {
    let err = "";
    const code = await main(["ci", "select", ...args], {
      stdout: () => {},
      stderr: (t) => {
        err += t;
      },
      cwd: "/",
    });
    expect(code).toBe(2);
    expect(err).toContain(text);
    expect(err).toContain("usage: squeal ci select");
  });

  it("is in ci's usage and the CLI help", async () => {
    let text = "";
    const io = {
      stdout: (t: string) => {
        text += t;
      },
      stderr: (t: string) => {
        text += t;
      },
      cwd: "/",
    };
    expect(await main(["ci"], io)).toBe(2);
    expect(text).toContain("usage: squeal ci select");
    text = "";
    expect(await main(["ci", "--help"], io)).toBe(0);
    expect(text).toContain("squeal ci select [--base <ref>] [--to <commit>]");
  });
});

describe("squeal ci select's shards and outputs (018 D38)", () => {
  it("refuses shards, --github-output or args over two runners, naming them", async () => {
    const r = repo();
    for (const args of [
      ["--shards", "2"],
      ["--github-output"],
      ["--format", "args"],
      ["--shard", "1/1"],
    ]) {
      const run = await r.select(args);
      expect(run.code).toBe(2);
      expect(run.err).toContain(
        "runners jest, node-test, pytest, vitest; name one with --runner or --project",
      );
    }
  });

  it("writes only compact keys to $GITHUB_OUTPUT, and the manifest to --out, making its directory", async () => {
    const r = repo();
    const outputs = join(r.dir, "github-output");
    writeFileSync(outputs, "earlier=1\n");
    const run = await r.select(
      [
        "--runner",
        "vitest",
        "--target-seconds",
        "0.5",
        "--github-output",
        "--out",
        "plans/new/plan.json",
      ],
      { GITHUB_OUTPUT: outputs },
    );
    expect(run.code).toBe(0);
    expect(run.out).toBe("");
    expect(readFileSync(outputs, "utf8")).toBe(
      [
        "earlier=1",
        "full=false",
        "selected_count=3",
        "shard_count=2",
        'matrix={"shard":[1,2]}',
        `export_commits=${r.base}`,
        "",
      ].join("\n"),
    );
    const plan = JSON.parse(readFileSync(join(r.root, "plans/new/plan.json"), "utf8"));
    const paths = plan.shards.map((s: { files: { path: string }[] }) => s.files.map((f) => f.path));
    expect(paths).toEqual([["src/a.test.ts"], ["src/b.test.ts", "src/c.test.ts"]]);
  });

  it("writes shard_count 1 and empty shard files for a full plan with no export", async () => {
    const r = selectRepo({ "src/a.test.ts": "t" });
    repos.push(r);
    r.pushMain();
    const outputs = join(r.dir, "github-output");
    writeFileSync(outputs, "");
    const run = await r.select(["--github-output"], { GITHUB_OUTPUT: outputs });
    expect(run.plan()).toMatchObject({
      full: true,
      reasons: ["no-export"],
      shards: [{ index: 1, files: [] }],
    });
    expect(readFileSync(outputs, "utf8")).toBe(
      'full=true\nselected_count=0\nshard_count=1\nmatrix={"shard":[1]}\nexport_commits=\n',
    );
  });

  it("writes an empty matrix when nothing is selected under --target-seconds", async () => {
    const r = repo();
    git(r.root, ["reset", "-q", "--hard", r.base]);
    const outputs = join(r.dir, "github-output");
    writeFileSync(outputs, "");
    const args = ["--runner", "vitest", "--target-seconds", "60", "--github-output"];
    await r.select(args, { GITHUB_OUTPUT: outputs });
    expect(readFileSync(outputs, "utf8")).toContain('shard_count=0\nmatrix={"shard":[]}\n');
  });

  it("filters list and json to one --shard", async () => {
    const r = repo();
    const list = await r.select(["--runner", "vitest", "--shard", "2/2", "--format", "list"]);
    expect(list.out).toBe("src/b.test.ts\nsrc/c.test.ts\n");
    const json = (await r.select(["--runner", "vitest", "--shard", "1/2"])).plan();
    expect(json.shards).toEqual([expect.objectContaining({ index: 1, count: 2 })]);
    const wrong = await r.select([
      "--runner",
      "vitest",
      "--target-seconds",
      "60",
      "--shard",
      "1/3",
    ]);
    expect(wrong.code).toBe(2);
    expect(wrong.err).toContain("the plan has 1");
  });
});

describe("squeal ci select's path views (018 D37)", () => {
  it("prints -z --relative-to-cwd for one project", async () => {
    const r = repo();
    const run = await r.select([
      "--project",
      "tools",
      "--format",
      "list",
      "-z",
      "--relative-to-cwd",
    ]);
    expect(run.out).toBe("test/plain.test.mjs\0test/x*y.test.mjs\0");
    const unit = await r.select(["--runner", "vitest", "--format", "list", "--relative-to-cwd"]);
    expect(unit.out).toBe("src/a.test.ts\nsrc/b.test.ts\nsrc/c.test.ts\n");
    expect((await r.select(["--format", "list", "--relative-to-cwd"])).code).toBe(2);
  });

  it("prints node-test args relative to its cwd with glob characters escaped", async () => {
    const r = repo();
    const run = await r.select(["--runner", "node-test", "--format", "args"]);
    expect(run.code).toBe(0);
    expect(run.out).toBe("test/plain.test.mjs\ntest/x[*]y.test.mjs\n");
  });

  it("prints jest paths after --runTestsByPath, and nothing when none is selected", async () => {
    const r = repo();
    expect((await r.select(["--runner", "jest", "--format", "args", "-z"])).out).toBe(
      "--runTestsByPath\0js/a.spec.js\0",
    );
    git(r.root, ["reset", "-q", "--hard", r.base]);
    expect((await r.select(["--runner", "jest", "--format", "args"])).out).toBe("");
  });

  it("fails a pytest plan closed when a selected path holds [", async () => {
    const r = repo();
    const plan = (await r.select(["--runner", "pytest"])).plan();
    expect(plan.projects[0]).toMatchObject({
      full: true,
      reasons: ["unsafe-path: py/test_[b].py"],
    });
    const args = await r.select(["--runner", "pytest", "--format", "args"]);
    expect(args.code).toBe(2);
    expect(args.err).toContain("py/test_[b].py is no safe pytest argument");
  });

  it("refuses --format args for a vitest plan found without --runner", async () => {
    const r = repo();
    const run = await r.select(["--project", "unit", "--format", "args"]);
    expect(run.code).toBe(2);
    expect(run.err).toContain("squeal ci record --select <manifest>");
  });
});
