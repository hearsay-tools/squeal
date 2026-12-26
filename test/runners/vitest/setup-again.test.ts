import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, outcomes, ref, SLOW } from "./helpers.js";

/*
 * Row 032-788: Vitest evaluates a setup file again for each test file, also in
 * a worker that keeps its modules (`isolate: false`). It finds the evaluated
 * one by its URL. The walk of the imports before a run must not give the file
 * another URL, or its hooks are there for the first test file of a worker only.
 */
const VITEST = join(import.meta.dirname, "../../../node_modules/vitest/vitest.mjs");
const FILES = ["test/a.test.ts", "test/b.test.ts", "test/c.test.ts"];
const TEST = [
  'import { expect, it } from "vitest";',
  'it("has the hook of the setup file", () => {',
  "  expect(globalThis.fresh).toBe(true);",
  "  globalThis.fresh = false;",
  "});",
  "",
].join("\n");
const setup = (log: string) =>
  [
    'import { appendFileSync } from "node:fs";',
    'import { beforeEach } from "vitest";',
    `appendFileSync(${JSON.stringify(log)}, "setup\\n");`,
    "beforeEach(() => { globalThis.fresh = true; });",
    "",
  ].join("\n");

interface Shape {
  /** Where the setup file is, from the root of the worktree. */
  readonly path: string;
  /** As `setupFiles` of the project in `pkg` names it. */
  readonly named?: string;
  /** A link to it, from the root, and what it holds. */
  readonly link?: readonly [path: string, target: string];
  readonly more?: string;
  readonly files?: Readonly<Record<string, string>>;
}

/** How often the setup file was evaluated, in Squeal's run and in Vitest's own. */
async function evaluated(shape: Shape): Promise<[squeal: number, plain: number, all: string[]]> {
  const named = shape.named ?? `./${shape.path.replace(/^pkg\//, "")}`;
  const fx = await openFixture("basic", {
    "vitest.config.ts": 'export default { test: { projects: ["pkg"] } };\n',
    "pkg/vitest.config.ts": `export default { test: { name: "pkg", include: ["test/*.test.ts"], isolate: false, maxWorkers: 1, setupFiles: [${JSON.stringify(named)}], ${shape.more ?? ""} } };\n`,
    ...Object.fromEntries(FILES.map((f) => [`pkg/${f}`, TEST])),
    ...shape.files,
  });
  const log = join(fx.root, "../evaluated-") + process.pid + fx.root.split("/").at(-1);
  const count = () => {
    const text = existsSync(log) ? readFileSync(log, "utf8") : "";
    rmSync(log, { force: true });
    return text.split("\n").length - 1;
  };
  fx.write(shape.path, setup(log));
  if (shape.link !== undefined) {
    const [path, target] = shape.link;
    mkdirSync(dirname(join(fx.root, path)), { recursive: true });
    symlinkSync(target, join(fx.root, path));
  }
  const files = FILES.map((f) => ref(`pkg/${f}`, "pkg"));
  await fx.adapter.environment();
  for (const file of files) await fx.adapter.closure(file);
  const report = await fx.adapter.run(files, fx.runOptions());
  expect([report.failure, report.fileErrors]).toEqual([null, []]);
  const squeal = count();
  execFileSync(process.execPath, [VITEST, "run"], { cwd: fx.root, stdio: "pipe" });
  return [squeal, count(), outcomes(report)];
}

// Not here: a name with `#`, which Vitest itself cannot load, and
// `viteModuleRunner: false`, where Squeal keeps no result.
describe("vitest adapter: setup files without isolation (032-788)", SLOW, () => {
  it.each<[string, Shape]>([
    ["in the project", { path: "pkg/setup.ts" }],
    ["outside the project", { path: "setup.ts", named: "../setup.ts" }],
    [
      "behind a link",
      { path: "real/setup.ts", link: ["pkg/setup.ts", "../real/setup.ts"], named: "./setup.ts" },
    ],
    [
      "of a linked package",
      {
        path: "packages/kit/setup.ts",
        link: ["pkg/node_modules/kit", "../../packages/kit"],
        named: "kit/setup.ts",
      },
    ],
    ["of a package", { path: "pkg/node_modules/kit/setup.mjs", named: "kit/setup.mjs" }],
    ["with a space in its name", { path: "pkg/my setup.ts" }],
    ["with a percent sign", { path: "pkg/100%.ts" }],
    ["with an escape in its name", { path: "pkg/a%20b.ts" }],
    ["with a letter beyond ASCII", { path: "pkg/żaba.ts" }],
    ["in a folder with brackets", { path: "pkg/[id]/(a)/setup.ts" }],
    ["in threads", { path: "pkg/setup.ts", more: 'pool: "threads"' }],
    ["in vmThreads", { path: "pkg/setup.ts", more: 'pool: "vmThreads"' }],
    ["in vmForks", { path: "pkg/setup.ts", more: 'pool: "vmForks"' }],
  ])("evaluates one %s as often as Vitest", async (_, shape) => {
    expect(await evaluated(shape)).toEqual([3, 3, ["pass", "pass", "pass"]]);
  });

  // Vitest 4 finds the evaluated file by its path, so no walk ever hid it.
  it("needs no mark on Vitest 4.1", async () => {
    const install = join(import.meta.dirname, "../../../node_modules/vitest-4.1");
    const options = `include: ["test/*.test.ts"], isolate: false, maxWorkers: 1, setupFiles: ["./setup.ts"]`;
    const fx = await openFixture(
      "vitest-4.1",
      {
        "package.json": '{ "name": "x", "private": true, "type": "module" }\n',
        "vitest.config.ts": `export default { test: { ${options} } };\n`,
        "setup.ts": setup("/dev/null"),
        ...Object.fromEntries(FILES.map((f) => [f, TEST])),
      },
      (root) => {
        mkdirSync(join(root, "node_modules"), { recursive: true });
        symlinkSync(install, join(root, "node_modules/vitest"));
        return createVitestAdapter({ root });
      },
    );
    const [environment] = await fx.adapter.environment();
    expect(environment?.runnerVersion).toMatch(/^4\.1\./);
    expect(environment?.resolvedConfig).not.toContain("repeatsSetup");
    const report = await fx.adapter.run(
      FILES.map((f) => ref(f)),
      fx.runOptions(),
    );
    expect(outcomes(report)).toEqual(["pass", "pass", "pass"]);
  });

  it("leaves a global setup file at once for each Vitest", async () => {
    const fx = await openFixture("basic", {
      "vitest.config.ts":
        'export default { test: { include: ["test/math.test.ts"], isolate: false, globalSetup: ["./global.ts"] } };\n',
      "global.ts":
        'import { appendFileSync } from "node:fs";\nappendFileSync(new URL("./log.txt", import.meta.url), "x");\nexport default () => {};\n',
    });
    await fx.adapter.environment();
    for (const _ of [1, 2]) {
      const report = await fx.adapter.run([ref("test/math.test.ts")], fx.runOptions());
      expect(report.failure).toBeNull();
      expect(fx.read("log.txt")).toBe("x");
    }
  });
});
