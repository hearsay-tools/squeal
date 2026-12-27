import { spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { AbsolutePath } from "../../../../src/core/types/common.js";
import { resolveJest } from "../../../../src/runners/jest/resolve.js";
import { takeRecorded } from "../../../../src/runners/observe/read.js";
import { observeEnv } from "../../../../src/runners/observe/runtime.js";
import { installJest, JEST_MAJORS } from "../../../helpers/jest-env.js";

/*
 * Row 032-1035: Jest runs `setupFiles` before the `try` that tears a file's runtime down. While
 * one failed, the file stayed the current one, and Jest's own read of the next test file was
 * recorded as an input of it. Here is a Jest project for each way to fail, in one process or in
 * Jest's workers: no file has another test file as an input, and each keeps what was read for it.
 */

const SRC = resolve(import.meta.dirname, "../../../../src/runners");
const OBSERVE_RUNTIME = join(SRC, "jest/runtime/observe-runtime.cjs");
const RECORDER = join(SRC, "observe/recorder.cjs") as AbsolutePath;

const read = (name: string) => `require("fs").readFileSync("data/${name}.txt");`;
/** A module that reads its text file and fails, each as `data/<name>.txt` names it. */
const failing = (name: string) => `${read(name)}\nthrow new Error("${name}");\n`;

interface Way {
  readonly config: string;
  readonly files: Readonly<Record<string, string>>;
  /** What each test file of the project has as an input. */
  readonly reads: readonly string[];
}

const environment = (body: string) =>
  `const { TestEnvironment } = require("jest-environment-node");\nmodule.exports = class extends TestEnvironment {${body}};\n`;

const WAYS: Readonly<Record<string, Way>> = {
  "setupFiles-throws": {
    config: `setupFiles: ["<rootDir>/setup.js"]`,
    // The read that nobody awaits is under way as the file ends.
    files: {
      "setup.js": `require("fs").promises.readFile("data/pending.txt");\n${failing("sync")}`,
    },
    reads: ["data/sync.txt", "data/pending.txt"],
  },
  "setupFiles-rejects": {
    config: `setupFiles: ["<rootDir>/fine.js", "<rootDir>/setup.js"]`,
    files: {
      "fine.js": `${read("fine")}\n`,
      "setup.js": `module.exports = async () => {\n  await new Promise((done) => setTimeout(done, 20));\n  ${failing("async")}};\n`,
    },
    reads: ["data/fine.txt", "data/async.txt"],
  },
  "setupFiles-esm": {
    config: `setupFiles: ["<rootDir>/setup.mjs"]`,
    files: {
      "setup.mjs": `import fs from "node:fs";\nawait new Promise((done) => setTimeout(done, 20));\nfs.readFileSync("data/esm.txt");\nthrow new Error("esm");\n`,
    },
    reads: ["data/esm.txt"],
  },
  "setupFilesAfterEnv-throws": {
    config: `setupFiles: ["<rootDir>/fine.js"], setupFilesAfterEnv: ["<rootDir>/after.js"]`,
    files: { "fine.js": `${read("fine")}\n`, "after.js": failing("after") },
    reads: ["data/fine.txt", "data/after.txt"],
  },
  "environment-constructor": {
    config: `testEnvironment: "<rootDir>/environment.js"`,
    files: {
      "environment.js": environment(`constructor(...a) { super(...a); throw new Error("e"); }`),
    },
    reads: [],
  },
  "environment-setup": {
    config: `testEnvironment: "<rootDir>/environment.js", setupFiles: ["<rootDir>/fine.js"]`,
    files: {
      "environment.js": environment(`async setup() { throw new Error("e"); }`),
      "fine.js": `${read("fine")}\n`,
    },
    reads: ["data/fine.txt"],
  },
  // The setup file fails for the first test file alone, and the others go on.
  "one-of-them": {
    config: `setupFiles: ["<rootDir>/setup.js"]`,
    files: {
      "setup.js": `${read("fine")}\nif (globalThis.failsHere) throw new Error("x");\n`,
      "environment.js": environment(
        `constructor(config, context) { super(config, context); this.global.failsHere = context.testPath.endsWith("t0.test.js"); }`,
      ),
    },
    reads: ["data/fine.txt"],
  },
  passes: {
    config: `setupFiles: ["<rootDir>/fine.js"]`,
    files: { "fine.js": `${read("fine")}\n` },
    reads: ["data/fine.txt", "data/own.txt"],
  },
};
const TESTS = ["t0.test.js", "t1.test.js", "t2.test.js"];
const test = `const fs = require("fs");
test("reads", () => {
  fs.readFileSync("data/own.txt");
  fs.appendFileSync(".pids", process.pid + "\\n");
});
`;

let scratch: string;
beforeAll(() => {
  scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-jest-ended-")));
});
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

function project(major: 29 | 30, name: string): AbsolutePath {
  const root = join(scratch, `jest-${major}-${name}`);
  const write = (path: string, text: string) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  write("package.json", `{ "name": "ended-fixture", "private": true }\n`);
  for (const data of ["sync", "pending", "async", "esm", "after", "fine", "own"])
    write(`data/${data}.txt`, "1\n");
  const projects = Object.entries(WAYS).map(([way, { config, files }], n) => {
    for (const [path, text] of Object.entries(files)) write(`${way}/${path}`, text);
    // Jest starts a new project's largest files first, so those of one way follow each other.
    for (const path of TESTS) write(`${way}/${path}`, `${test}//${"-".repeat(100 * (9 - n))}\n`);
    const own = way === "one-of-them" ? `testEnvironment: "<rootDir>/environment.js", ` : "";
    return `{ rootDir: "${join(root, way)}", runtime: ${JSON.stringify(OBSERVE_RUNTIME)}, ${own}${config} }`;
  });
  write("jest.config.js", `module.exports = { projects: [\n${projects.join(",\n")}\n] };\n`);
  write(
    "global.config.js",
    `module.exports = { globalSetup: "<rootDir>/global.js", testEnvironment: "node", runtime: ${JSON.stringify(OBSERVE_RUNTIME)} };\n`,
  );
  write(
    "global.js",
    `module.exports = async () => { ${read("sync")} throw new Error("global"); };\n`,
  );
  const jest = realpathSync(join(installJest(major), "node_modules/jest"));
  mkdirSync(join(root, "node_modules"));
  symlinkSync(jest, join(root, "node_modules/jest"));
  symlinkSync(environmentNode(jest), join(root, "node_modules/jest-environment-node"));
  return root as AbsolutePath;
}

/** `jest-environment-node` of this Jest, which only `jest-config` reaches in pnpm's strict layout. */
function environmentNode(jest: string): string {
  const beside = (from: string, name: string) => realpathSync(join(from, "..", name));
  const core = beside(jest, "@jest/core");
  return beside(realpathSync(join(core, "../..", "jest-config")), "jest-environment-node");
}

function runJest(root: AbsolutePath, config: string, args: readonly string[]) {
  const resolution = resolveJest("ended", root, root);
  if (!resolution.ok) throw new Error(resolution.note);
  const out = join(root, ".observed") as AbsolutePath;
  mkdirSync(out);
  const env = observeEnv(RECORDER, { out, root, skip: [] }, process.env.NODE_OPTIONS);
  const run = spawnSync(
    process.execPath,
    [
      resolution.install.bin,
      "--config",
      join(root, config),
      "--ci",
      "--cacheDirectory",
      join(root, ".cache"),
      ...args,
    ],
    {
      cwd: root,
      encoding: "utf8",
      timeout: 120_000,
      env: {
        ...process.env,
        ...env,
        NODE_OPTIONS: `${env.NODE_OPTIONS} --experimental-vm-modules`,
        SQUEAL_JEST_RUNTIME: resolution.install.runtime,
      },
    },
  );
  const inputs = new Map<string, string[]>();
  for (const [file, { paths }] of takeRecorded(out)) {
    const rel = (path: string) =>
      path.startsWith(root + sep) ? path.slice(root.length + 1) : path;
    inputs.set(rel(file), [...paths].map(rel));
  }
  return { run, inputs };
}

describe.each(JEST_MAJORS)("a file whose run fails before its tests, on Jest %i", (major) => {
  describe.each([
    ["in one process", ["--runInBand"]],
    ["in Jest's workers", ["--maxWorkers=2"]],
  ] as const)("%s", (name, args) => {
    let root: AbsolutePath;
    let ran: ReturnType<typeof runJest>;
    beforeAll(() => {
      root = project(major, args[0].slice(2, 5));
      ran = runJest(root, "jest.config.js", args);
    }, 240_000);

    it("runs where it says, and fails as each project means to", () => {
      const pids = new Set(
        readFileSync(join(root, ".pids"), "utf8").trim().split("\n").map(Number),
      );
      expect(pids.has(ran.run.pid), ran.run.stderr).toBe(name === "in one process");
      // Two of `one-of-them` and the three of `passes`.
      expect(ran.run.stderr).toMatch(/Tests: +5 passed, 5 total/);
      // The failure is the project's own, with no frame of Squeal's.
      expect(ran.run.stderr).not.toContain("observe-runtime.cjs");
    });

    it.each(Object.keys(WAYS))("%s: no other test file, and all that was read for it", (way) => {
      for (const file of TESTS) {
        const inputs = ran.inputs.get(`${way}/${file}`) ?? [];
        const others = inputs.filter((p) => p.endsWith(".test.js") && p !== `${way}/${file}`);
        expect(others, `${way}/${file}`).toEqual([]);
        expect(inputs, `${way}/${file}`).toEqual(
          expect.arrayContaining([...(WAYS[way]?.reads ?? [])]),
        );
      }
    });
  });

  it("has no input of any file when the global setup fails", () => {
    const { run, inputs } = runJest(project(major, "global"), "global.config.js", ["--runInBand"]);
    expect(run.status, run.stderr).toBe(1);
    expect([...inputs.keys()]).toEqual([]);
  }, 240_000);
});
