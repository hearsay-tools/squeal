import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { CoverageRun } from "../../../src/core/code/coverage/types.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { JestProject } from "../../../src/core/types/policy-jest.js";
import { createJestAdapter } from "../../../src/runners/jest/adapter.js";
import { installJest, JEST_MAJORS } from "../../helpers/jest-env.js";

/*
 * 032-1034: a warm worker loads Jest's own modules from Node's compile cache
 * in Squeal's folder. A test sees nothing of it, coverage is the same with
 * and without it, and a folder that Node cannot use costs only time.
 */

const PROJECT: JestProject = {
  name: "app",
  config: "jest.config.js",
  include: [],
  exclude: [],
  args: [],
  env: {},
};
const TEST = { project: "app", path: "test/a.test.js" };
const ASK = `const m = require("node:module");
const said = { dir: String(m.getCompileCacheDir?.()), env: Object.keys(process.env).filter((k) => /COMPILE_CACHE/.test(k)) };`;
const FILES: Readonly<Record<string, string>> = {
  "package.json": `{ "name": "app", "private": true }\n`,
  // Node loads the source here too, so its own copy is in the cache.
  "jest.config.js": `require("./src/branches");
module.exports = { testEnvironment: "node", testMatch: ["<rootDir>/test/**/*.test.js"], transform: { "\\\\.js$": "<rootDir>/transform.cjs" } };\n`,
  "transform.cjs": `require("./src/branches").pick(1);
module.exports = { process: (code) => ({ code }) };\n`,
  "src/branches.js": `exports.pick = (n) => {
  if (n > 2) return big(n);
  return n === 0 ? none() : [n].map((x) => x + 1)[0];
};
function big(n) { return n * 2; }
function none() { return "none"; }
exports.unused = () => [1].map((x) => x);\n`,
  "child.cjs": `${ASK}\nconsole.log(JSON.stringify(said));\n`,
  "thread.cjs": `${ASK}\nrequire("node:worker_threads").parentPort.postMessage(said);\n`,
  [TEST.path]: `const { execFileSync } = require("node:child_process");
const { Worker } = require("node:worker_threads");
const { join } = require("node:path");
const { writeFileSync } = require("node:fs");
const { pick } = require("../src/branches");
${ASK}
test("asks", async () => {
  expect([pick(1), pick(3)]).toEqual([2, 6]);
  const root = join(__dirname, "..");
  const child = JSON.parse(execFileSync(process.execPath, [join(root, "child.cjs")], { encoding: "utf8" }));
  const worker = new Worker(join(root, "thread.cjs"));
  const thread = await new Promise((done, fail) => worker.once("message", done).once("error", fail));
  writeFileSync(join(root, "said.json"), JSON.stringify({ said, child, thread }));
});\n`,
};
const NOTHING = { dir: "undefined", env: [] };

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-jest-compiled-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
const SLOW = { timeout: 240_000 };

describe.each(JEST_MAJORS)("the compile cache of a Jest %i worker (032-1034)", (major) => {
  function project(name: string) {
    const root = join(scratch, `${name}-${major}`) as AbsolutePath;
    for (const [path, text] of Object.entries(FILES)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    mkdirSync(join(root, "node_modules"));
    const jest = realpathSync(join(installJest(major), "node_modules/jest"));
    symlinkSync(jest, join(root, "node_modules/jest"));
    const cacheDir = `${root}-cache` as AbsolutePath;
    const compiled = join(cacheDir, "compiled");
    let runs = 0;
    /** One worker from its start to its exit, which writes what it compiled. */
    const worker = async (env: Record<string, string> = {}) => {
      const ran: CoverageRun[] = [];
      const adapter = await createJestAdapter(
        { ...PROJECT, env },
        {
          root,
          cacheDir,
          coverage: { enabled: () => true, collected: (r) => ran.push(r) },
        },
      );
      const runId = `run-${runs++}`;
      const logDir = join(`${root}-logs`, runId) as AbsolutePath;
      const report = await adapter.run([TEST], { runId, logDir, timeoutMs: 120_000 });
      expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
      const payloads = ran.flatMap((r) => r.files.map((f) => readFileSync(f.payload, "utf8")));
      expect(payloads).toHaveLength(1);
      const said = JSON.parse(readFileSync(join(root, "said.json"), "utf8")) as unknown;
      await adapter.close();
      return { coverage: counted(payloads[0] ?? ""), said };
    };
    return { compiled, worker };
  }

  it("is Squeal's own, and no test, child or thread of it sees it", SLOW, async () => {
    const { compiled, worker } = project("seen");
    const said = { said: NOTHING, child: NOTHING, thread: NOTHING };
    expect((await worker()).said).toEqual(said);
    const kept = files(compiled);
    expect(kept.length).toBeGreaterThan(100);
    expect((await worker()).said).toEqual(said);
    // The second worker compiled nothing anew that the first one kept.
    expect(files(compiled)).toEqual(expect.arrayContaining(kept));
  });

  it("leaves the coverage as it is without it", SLOW, async () => {
    const { compiled, worker } = project("coverage");
    const without = await worker({ NODE_DISABLE_COMPILE_CACHE: "1" });
    expect(files(compiled)).toEqual([]);
    expect(without.coverage).toContain("branches.js");
    const cold = await worker();
    expect(files(compiled)).not.toEqual([]);
    const warm = await worker();
    expect([cold.coverage, warm.coverage]).toEqual([without.coverage, without.coverage]);
  });

  it("costs only time when Node cannot use its folder", SLOW, async () => {
    const { compiled, worker } = project("damaged");
    const { coverage } = await worker();
    for (const [i, { path }] of files(compiled).entries())
      writeFileSync(path, i % 2 === 0 ? "" : readFileSync(path).fill(7, 40));
    expect((await worker()).coverage).toBe(coverage);

    rmSync(compiled, { recursive: true });
    mkdirSync(compiled, { mode: 0o500 });
    expect((await worker()).coverage).toBe(coverage);
    chmodSync(compiled, 0o700);

    rmSync(compiled, { recursive: true });
    writeFileSync(compiled, "a file");
    expect((await worker()).coverage).toBe(coverage);
    expect(readFileSync(compiled, "utf8")).toBe("a file");
  });
});

/** What V8 counted, by script: every function with its ranges. */
function counted(payload: string): string {
  const { result } = JSON.parse(payload) as { result: { url: string; functions: unknown }[] };
  const scripts = result.map(({ url, functions }) => ({ url, functions }));
  return JSON.stringify(
    scripts.sort((a, b) => a.url.localeCompare(b.url)),
    null,
    1,
  );
}

/** Every file below `dir` with the time that it was written. */
function files(dir: string): { path: string; at: number }[] {
  let names: string[] = [];
  try {
    names = readdirSync(dir, { recursive: true, encoding: "utf8" });
  } catch {
    return [];
  }
  return names
    .map((name) => join(dir, name))
    .filter((path) => statSync(path).isFile())
    .map((path) => ({ path, at: statSync(path).mtimeMs }));
}
