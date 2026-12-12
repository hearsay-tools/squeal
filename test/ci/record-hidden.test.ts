import { describe, expect, it } from "vitest";
import { observedOf, passesRecorded, RUNNERS, type Runner, SLOW } from "./record-hidden-kit.js";

/*
 * Row 018-107 (b), spec 018 D8: `squeal ci record` gives a project's tests
 * the outcome they have unrecorded when they start Node children and
 * Workers and compare what those see: `NODE_OPTIONS`, env names,
 * `execArgv`, stderr, with an env of their own and without. Every one of
 * those processes and threads is still recorded: the part holds the
 * evidence and the observed reads of what they load and read. For Vitest's
 * hook entry and node:test's.
 */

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
  // Row 018-110: a test worker's children carry its test file, hidden as the rest of the recording.
  "a grandchild inherits the test's env": () => {
    const r = spawnSync(node, ["-e", "process.stdout.write(require('node:child_process').execFileSync(process.execPath, ['child.mjs']))"], { encoding: "utf8" });
    return [{ ...JSON.parse(r.stdout), stderr: r.stderr }, { o: null, a: [], keys: mine(), stderr: "" }];
  },
  // Review 0.1.805 B1: a program outside Node runs no hook, so no test file may ride in its env.
  "a shell sees no test-file variable, with an env of its own and inherited": () => {
    const sh = (env) => spawnSync("sh", ["-c", 'printf "%s" "\${SQUEAL_CI_TEST_FILE-unset}"'], { encoding: "utf8", ...(env ? { env } : {}) }).stdout;
    return [[sh({ PATH }), sh()], ["unset", "unset"]];
  },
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

describe("a recorded command's processes see what they would unrecorded (row 018-107)", () => {
  it.each(Object.keys(RUNNERS) as Runner[])(
    "%s: its tests pass recorded as unrecorded, every child and Worker recorded",
    SLOW,
    async (runner) => {
      const part = await passesRecorded(runner, COMMON);
      const workers = ["own", "inherited", "shared"].flatMap((n) => [`${n}.txt`, `${n}.cjs`]);
      const read = ["lib.mjs", "config.json", ...workers];
      for (const path of read) expect(part?.evidence, path).toHaveProperty([path]);
      if (runner === "vitest") {
        for (const path of read) expect(observedOf(part), path).toContain(path);
      } else expect(observedOf(part)).toContain("lib.mjs");
    },
  );
});
