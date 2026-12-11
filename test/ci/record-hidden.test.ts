import { spawnSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import type { Part } from "../../src/core/ci/parts.js";
import { OBSERVE_VARIABLE } from "../../src/runners/observe/runtime.js";
import { UNOBSERVED } from "../../src/runners/process/recorders.js";
import { project, record, reporterPair } from "../runners/node-test/ci-record-kit.js";
import { VITEST } from "./fixture.js";

/*
 * Row 018-107 (b), spec 018 D8: `squeal ci record` gives a project's tests
 * the outcome they have unrecorded when they start Node children and
 * Workers and compare what those see: `NODE_OPTIONS`, env names,
 * `execArgv`, stderr, with an env of their own and without. Every one of
 * those processes and threads is still recorded: the part holds the
 * evidence and the observed reads of what they load and read. For Vitest's
 * hook entry and node:test's.
 */

const SLOW = { timeout: 120_000 } as const;

/**
 * What a Node child sees, printed as JSON; `PATH` aside, and the variables
 * of the daemon's node:test module recorder, which `ci record` loads as the
 * daemon does and which shows them as it does locally (out of row 018-107).
 */
const CHILD = `process.stdout.write(JSON.stringify({
  o: process.env.NODE_OPTIONS ?? null,
  a: process.execArgv,
  keys: Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort(),
}));
`;

/** What a Worker sees, posted back; it reads `<data>.txt` and loads `<data>.cjs`, its data the name. */
const WORKER = `const { parentPort, workerData } = require("node:worker_threads");
require("node:fs").readFileSync(require("node:path").join(__dirname, workerData + ".txt"), "utf8");
require("./" + workerData + ".cjs");
parentPort.postMessage({
  o: process.env.NODE_OPTIONS ?? null,
  keys: Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort(),
});
`;

/** The checks each runner's test file makes: each returns what it saw and what it should. */
const CHECKS = `import { spawnSync } from "node:child_process";
import { SHARE_ENV, Worker } from "node:worker_threads";
const node = process.execPath;
const PATH = process.env.PATH;
const mine = () =>
  Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort();
const NO = { o: null, a: [], keys: [], stderr: "" };
const child = (env) => {
  const r = spawnSync(node, ["child.mjs"], { encoding: "utf8", ...(env ? { env } : {}) });
  return { ...JSON.parse(r.stdout), stderr: r.stderr };
};
// A Worker that fails says why at once: an error, or its exit code without a message.
const worker = (data, env) =>
  new Promise((resolve, reject) => {
    const w = new Worker(new URL("./worker.cjs", import.meta.url), { workerData: data, ...(env === undefined ? {} : { env }) });
    let seen;
    w.on("message", (message) => { seen = message; });
    w.on("error", reject);
    w.on("exit", (code) => (code === 0 && seen !== undefined ? resolve(seen) : reject(new Error("Worker exit " + code))));
  });
export const CHECKS = {
  "the test's own env holds no NODE_OPTIONS and no SQUEAL_CI_ name": () => [
    [process.env.NODE_OPTIONS ?? null, mine().filter((k) => k.startsWith("SQUEAL_CI_"))],
    [null, []],
  ],
  "a child inherits the test's env": () => [child(), { o: null, a: [], keys: mine(), stderr: "" }],
  "a child with an env of its own sees that env": () => [child({ PATH }), NO],
  "a child sees the NODE_OPTIONS the test gave": () => [
    child({ PATH, NODE_OPTIONS: "--no-warnings" }),
    { ...NO, o: "--no-warnings", keys: ["NODE_OPTIONS"] },
  ],
  "a child sees an empty NODE_OPTIONS as given": () => [
    child({ PATH, NODE_OPTIONS: "" }),
    { ...NO, o: "", keys: ["NODE_OPTIONS"] },
  ],
  "a CLI child loads a module and reads a file no argument names": () => [
    spawnSync(node, ["cli.mjs"], { encoding: "utf8" }).stdout,
    "1\\n",
  ],
  "a Worker with an env of its own sees that env": async () => [
    await worker("own", { PATH }),
    { o: null, keys: [] },
  ],
  "a Worker inherits the test's env": async () => [
    await worker("inherited"),
    { o: null, keys: mine() },
  ],
  "a SHARE_ENV Worker shares the test's env": async () => [
    await worker("shared", SHARE_ENV),
    { o: null, keys: mine() },
  ],
};
`;

const COMMON = {
  "child.mjs": CHILD,
  "worker.cjs": WORKER,
  "checks.mjs": CHECKS,
  "cli.mjs": [
    'import { readFileSync } from "node:fs";',
    'import { greet } from "./lib.mjs";',
    'const { x } = JSON.parse(readFileSync(new URL("./config.json", import.meta.url), "utf8"));',
    'process.stdout.write(greet(x) + "\\n");',
    "",
  ].join("\n"),
  "lib.mjs": "export const greet = (s) => String(s);\n",
  "config.json": '{"x":1}\n',
  "own.txt": "own\n",
  "own.cjs": "module.exports = 1;\n",
  "inherited.txt": "inherited\n",
  "inherited.cjs": "module.exports = 1;\n",
  "shared.txt": "shared\n",
  "shared.cjs": "module.exports = 1;\n",
  "package.json": '{ "name": "u", "private": true, "type": "module" }\n',
};

const RUNNERS = {
  vitest: {
    files: {
      ...COMMON,
      "vitest.config.mjs":
        'import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["children.test.mjs"], testTimeout: 60_000 } });\n',
      "children.test.mjs": [
        'import { expect, it } from "vitest";',
        'import { CHECKS } from "./checks.mjs";',
        "for (const [name, check] of Object.entries(CHECKS)) {",
        "  it(name, async () => {",
        "    const [seen, want] = await check();",
        "    expect(seen).toEqual(want);",
        "  });",
        "}",
        "",
      ].join("\n"),
    },
    command: () => [process.execPath, VITEST, "run"],
  },
  "node:test": {
    files: {
      ...COMMON,
      "squeal.config.json": '{"nodeTest":[{"name":"u","include":["children.test.mjs"]}]}\n',
      "children.test.mjs": [
        'import { deepStrictEqual } from "node:assert";',
        'import { test } from "node:test";',
        'import { CHECKS } from "./checks.mjs";',
        "for (const [name, check] of Object.entries(CHECKS)) {",
        "  test(name, async () => {",
        "    const [seen, want] = await check();",
        "    deepStrictEqual(seen, want);",
        "  });",
        "}",
        "",
      ].join("\n"),
    },
    command: () => [
      process.execPath,
      "--test",
      "--test-reporter=spec",
      "--test-reporter-destination=stderr",
      ...reporterPair(),
      "children.test.mjs",
    ],
  },
} as const;

/**
 * The env of a CI job: none of this run's own Node options, Squeal's or
 * Vitest's variables. `UNOBSERVED` keeps a daemon's recorder that runs this
 * test out of the command's processes, which it would otherwise enter.
 */
function jobEnv(): NodeJS.ProcessEnv {
  const kept = Object.entries(process.env).filter(
    ([name]) =>
      name !== "NODE_OPTIONS" &&
      name !== "NODE_TEST_CONTEXT" &&
      !name.startsWith("SQUEAL_") &&
      !name.startsWith("VITEST"),
  );
  return { ...Object.fromEntries(kept), [OBSERVE_VARIABLE]: UNOBSERVED };
}

/** Everything the part says it observed for its one test file. */
const observedOf = (part: Part | undefined) => JSON.stringify(part?.testFiles[0]?.observed ?? {});

describe("a recorded command's processes see what they would unrecorded (row 018-107)", () => {
  it.each(Object.keys(RUNNERS) as (keyof typeof RUNNERS)[])(
    "%s: its tests pass recorded as unrecorded, every child and Worker recorded",
    SLOW,
    async (runner) => {
      const { files, command } = RUNNERS[runner];
      const env = jobEnv();
      const root = project(files, "all");
      const [program, ...args] = command();
      const plain = spawnSync(program as string, args, { cwd: root, env, encoding: "utf8" });
      expect(plain.status, `${plain.stdout}${plain.stderr}`).toBe(0);

      const recorded = await record(root, command(), { ...env, CI: "true" });
      expect(recorded.code, recorded.stderr).toBe(0);
      const part = recorded.parts.find((p) => p.testFiles.length > 0);
      expect(part?.testFiles.map((f) => [f.path, f.outcome])).toEqual([
        ["children.test.mjs", "pass"],
      ]);
      const workers = ["own", "inherited", "shared"].flatMap((n) => [`${n}.txt`, `${n}.cjs`]);
      const read = ["lib.mjs", "config.json", ...workers];
      for (const path of read) expect(part?.evidence, path).toHaveProperty([path]);
      if (runner === "vitest") {
        for (const path of read) expect(observedOf(part), path).toContain(path);
      } else expect(observedOf(part)).toContain("lib.mjs");
    },
  );
});
