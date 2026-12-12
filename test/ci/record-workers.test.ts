import { describe, expect, it } from "vitest";
import {
  passesRecorded,
  RUNNERS,
  type Runner,
  recordedPassing,
  SLOW,
} from "./record-hidden-kit.js";

/*
 * Row 018-107, review 0.1.803 B4 and B5 (spec 018 D8, D9): Workers of a
 * recorded test see what they see unrecorded, and are recorded.
 *
 * B5: a Worker that runs a `--require` of its own `execArgv`, or of its
 * thread's, loads the hooks first, so that preload sees the env the Worker
 * was given and cannot reach the hooks' own writes: the Worker's reads are
 * in the part.
 *
 * B4: nothing writes the env a `SHARE_ENV` Worker shares while it starts. A
 * child spawned meanwhile, from an options getter of that Worker or from
 * another shared thread held at that moment by a barrier, sees the test's
 * `NODE_OPTIONS`: none, or `""`.
 *
 * Review 0.1.803-r2 B5: a `SHARE_ENV` Worker with an `execArgv` of its own
 * runs a `--require` of the shared `NODE_OPTIONS` before any hook could
 * load. It starts without the hooks, as unrecorded, so that preload sees
 * none of their writes, and the run's evidence is withheld: a project of
 * its own (`SHARED_FILES`), since that cancels every path of the run.
 */

/** What a Node child sees, printed as JSON; `PATH` and the node:test module recorder's variables aside. */
const CHILD = `process.stdout.write(JSON.stringify({
  o: process.env.NODE_OPTIONS ?? null,
  a: process.execArgv,
  keys: Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort(),
}));
`;

/** What `env` shows, as a test compares it. */
const VIEW = `const view = () => ({
  o: process.env.NODE_OPTIONS ?? null,
  keys: Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort(),
});
`;

/**
 * A preload that records what it saw at load and refuses every write made
 * through the hooks' own `fs` (`own-fs.cjs`): one that reaches it means the
 * hooks took `fs` after this preload had wrapped it. The node:test module
 * recorder's writes reach it whatever the order (Node's `appendFileSync`
 * looks up `fs.writeFileSync` at the call), so only that caller counts.
 */
const SPY = `${VIEW}
const fs = require("node:fs");
globalThis.__spy = view();
globalThis.__own = 0;
const own = () => /[\\/]own-fs\\.cjs:/.test(new Error().stack ?? "");
for (const name of ["openSync", "writeSync", "writeFileSync", "appendFileSync", "renameSync", "mkdirSync"]) {
  const original = fs[name];
  fs[name] = function (...args) {
    if (own()) {
      globalThis.__own += 1;
      throw Object.assign(new Error("the hooks' own write"), { code: "EACCES" });
    }
    return original.apply(this, args);
  };
}
`;

/** A Worker: reads `<data>.txt`, loads `<data>.cjs`, posts what it saw, the hooks' own writes its spy saw among it. */
const WORKER = `${VIEW}
const { parentPort, workerData } = require("node:worker_threads");
require("node:fs").readFileSync(require("node:path").join(__dirname, workerData + ".txt"), "utf8");
require("./" + workerData + ".cjs");
// After the turn, so the hooks' evidence of these reads has gone out.
setImmediate(() =>
  parentPort.postMessage({ a: process.execArgv, spy: globalThis.__spy ?? null, own: globalThis.__own ?? null, ...view() }),
);
`;

/** A Worker that starts one with no `execArgv` of its own, the env `workerData.env` names, and posts what it posts. */
const OUTER = `const { parentPort, SHARE_ENV, Worker, workerData } = require("node:worker_threads");
const env = { own: { PATH: process.env.PATH }, inherited: undefined, shared: SHARE_ENV }[workerData.env];
const file = require("node:path").join(__dirname, "worker.cjs");
const w = new Worker(file, { workerData: workerData.data, ...(env === undefined ? {} : { env }) });
w.on("message", (m) => parentPort.postMessage(m));
w.on("error", (e) => { throw e; });
`;

/** A shared thread: once the barrier opens, spawns a child, posts what it saw, then lets the barrier's holder go on. */
const SPAWNER = `const { parentPort, workerData: flag } = require("node:worker_threads");
const { spawnSync } = require("node:child_process");
Atomics.wait(flag, 0, 0, 30_000);
const r = spawnSync(process.execPath, [require("node:path").join(__dirname, "child.mjs")], { encoding: "utf8" });
parentPort.postMessage({ ...JSON.parse(r.stdout), stderr: r.stderr });
Atomics.store(flag, 0, 2);
Atomics.notify(flag, 0);
`;

/** What both projects' `checks.mjs` share. */
const PRELUDE = `import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { SHARE_ENV, Worker } from "node:worker_threads";
const node = process.execPath;
const PATH = process.env.PATH;
const REQUIRE = ["--require", fileURLToPath(new URL("./spy.cjs", import.meta.url))];
const mine = () =>
  Object.keys(process.env).filter((k) => k !== "PATH" && !k.startsWith("SQUEAL_NODE_TEST_")).sort();
const child = () => {
  const r = spawnSync(node, ["child.mjs"], { encoding: "utf8" });
  return { ...JSON.parse(r.stdout), stderr: r.stderr };
};
// A Worker's first message; one that fails says why at once.
const posted = (w) =>
  new Promise((resolve, reject) => {
    let seen;
    w.on("message", (message) => { seen ??= message; });
    w.on("error", reject);
    w.on("exit", (code) => (code === 0 && seen !== undefined ? resolve(seen) : reject(new Error("Worker exit " + code))));
  });
const at = (file) => new URL(file, import.meta.url);
const worker = (data, options) => posted(new Worker(at("./worker.cjs"), { workerData: data, ...options }));
const outer = (data, env) =>
  posted(new Worker(at("./outer.cjs"), { workerData: { data, env }, execArgv: REQUIRE }));
const view = (keys) => ({ o: null, keys });
const seen = (keys) => ({ a: REQUIRE, spy: view(keys), own: 0, ...view(keys) });
`;

const CHECKS = `${PRELUDE}
const ENVS = { own: () => ({ env: { PATH } }), inherited: () => ({}), shared: () => ({ env: SHARE_ENV }) };
export const CHECKS = {};
for (const [name, options] of Object.entries(ENVS)) {
  const keys = () => (name === "own" ? [] : mine());
  CHECKS["a Worker with its own --require, env " + name + ", loads it after the hooks"] = async () => [
    await worker("req-" + name, { ...options(), execArgv: REQUIRE }),
    seen(keys()),
  ];
  CHECKS["a Worker inheriting a --require, env " + name + ", loads it after the hooks"] = async () => [
    await outer("inh-" + name, name),
    seen(keys()),
  ];
}
for (const [label, value] of [["unset", undefined], ["empty", ""]]) {
  CHECKS["a child spawned from a SHARE_ENV Worker's options getter sees NODE_OPTIONS " + label] = async () => {
    if (value !== undefined) process.env.NODE_OPTIONS = value;
    try {
      let spawned;
      const options = { workerData: "getter", env: SHARE_ENV, get transferList() { spawned ??= child(); return []; } };
      await posted(new Worker(at("./worker.cjs"), options));
      return [spawned, { o: value ?? null, a: [], keys: mine(), stderr: "" }];
    } finally {
      delete process.env.NODE_OPTIONS;
    }
  };
}
CHECKS["a shared thread's child, spawned while a SHARE_ENV Worker starts, sees the test's env"] = async () => {
  const flag = new Int32Array(new SharedArrayBuffer(4));
  const spawner = posted(new Worker(at("./spawner.cjs"), { env: SHARE_ENV, workerData: flag }));
  // The second Worker's start holds here until the first thread has spawned its child; Node reads it twice.
  const options = {
    workerData: "racer",
    env: SHARE_ENV,
    get transferList() {
      if (Atomics.load(flag, 0) !== 0) return [];
      Atomics.store(flag, 0, 1);
      Atomics.notify(flag, 0);
      Atomics.wait(flag, 0, 1, 30_000);
      return [];
    },
  };
  const racer = posted(new Worker(at("./worker.cjs"), options));
  const [spawned] = await Promise.all([spawner, racer]);
  return [spawned, { o: null, a: [], keys: mine(), stderr: "" }];
};
`;

const DATA = [
  ...["own", "inherited", "shared"].flatMap((env) => [`req-${env}`, `inh-${env}`]),
  "getter",
  "racer",
];

const FILES: Record<string, string> = {
  "child.mjs": CHILD,
  "spy.cjs": SPY,
  "worker.cjs": WORKER,
  "outer.cjs": OUTER,
  "spawner.cjs": SPAWNER,
  "checks.mjs": CHECKS,
  "package.json": '{ "name": "u", "private": true, "type": "module" }\n',
  ...Object.fromEntries(
    DATA.flatMap((name) => [
      [`${name}.txt`, `${name}\n`],
      [`${name}.cjs`, "module.exports = 1;\n"],
    ]),
  ),
};

/** The reviewer's ordering: the test names a preload in the env it then shares with a Worker of `execArgv: []`. */
const SHARED_CHECKS = `${PRELUDE}
export const CHECKS = {
  "a SHARE_ENV Worker of execArgv [] runs a --require of the shared NODE_OPTIONS as unrecorded": async () => {
    const options = REQUIRE.join(" ");
    process.env.NODE_OPTIONS = options;
    try {
      const keys = mine();
      const posted = await worker("opts", { env: SHARE_ENV, execArgv: [] });
      return [posted, { a: [], spy: { o: options, keys }, own: 0, o: options, keys }];
    } finally {
      delete process.env.NODE_OPTIONS;
    }
  },
};
`;

const SHARED_FILES: Record<string, string> = {
  ...FILES,
  "checks.mjs": SHARED_CHECKS,
  "opts.txt": "opts\n",
  "opts.cjs": "module.exports = 1;\n",
};

describe("a recorded test's Workers (review 0.1.803 B4, B5)", () => {
  it.each(Object.keys(RUNNERS) as Runner[])(
    "%s: its tests pass recorded as unrecorded, every Worker's reads in the part",
    SLOW,
    async (runner) => {
      const part = await passesRecorded(runner, FILES);
      for (const name of DATA) {
        for (const path of [`${name}.txt`, `${name}.cjs`]) {
          expect(part?.evidence, path).toHaveProperty([path]);
        }
      }
    },
  );

  it.each(Object.keys(RUNNERS) as Runner[])(
    "%s: a SHARE_ENV Worker's preload from the shared NODE_OPTIONS sees no hook write, and the run is withheld (review 0.1.803-r2 B5)",
    SLOW,
    async (runner) => {
      const { part, stderr } = await recordedPassing(runner, SHARED_FILES);
      expect(part?.touched).toBe("all");
      expect(part?.evidence).not.toHaveProperty(["opts.txt"]);
      // Row 018-110: `ci record` says why, naming the test file that started the Worker.
      expect(stderr).toContain(
        "squeal ci record: children.test.mjs started a Worker whose NODE_OPTIONS runs a --require ahead of Squeal's hooks, which this recording cannot follow, so ci export can use no test file of this command; run children.test.mjs outside the recorded command\n",
      );
    },
  );
});
