import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { ci, cloneOf, committed, recordVitest, scratch, VITEST } from "../ci/fixture.js";
import { project, record, reporterPair } from "../runners/node-test/ci-record-kit.js";

/*
 * Row 018-110 (spec 018 D8, D9): a recorded test that starts a process
 * under another recording withholds every path of its command (row
 * 018-23), which stays. `ci record` now says so in one line, naming the
 * test file when the withholding process knows it, and `ci export` counts
 * the part's files under that reason. The fixture is the research probe's
 * (`research/probes/ci-export-uncertified/`): `a.test.ts` alone, then with
 * `b.test.ts`, whose child names another recording. A test worker records
 * its file for the processes below it in the recording's own directory,
 * never in their environment (review 0.1.805 B1), so a shell sees no new
 * variable, and an outer or ambient value is never read (S1).
 */

const SLOW = { timeout: 180_000 } as const;

/** An env naming another recording, as a test that runs `squeal ci record` itself gives its command. */
const FOREIGN = `{ ...process.env, SQUEAL_CI_RECORD: JSON.stringify({ another: "recording" }) }`;

const FILES = {
  "package.json": JSON.stringify({ name: "ci-withheld", private: true, type: "module" }),
  "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"] } });\n`,
  "a.ts": "export const a = 1;\n",
  "a.test.ts": `import { expect, test } from "vitest";\nimport { a } from "./a.js";\ntest("a", () => expect(a).toBe(1));\n`,
};

const B_TEST = `import { execFileSync } from "node:child_process";
import { expect, test } from "vitest";
test("b", () => {
  const out = execFileSync(process.execPath, ["-e", "process.stdout.write('ok')"], { env: ${FOREIGN} });
  expect(String(out)).toBe("ok");
});
`;

/** A Worker whose own env names another recording. */
const WORKER_TEST = `import { Worker } from "node:worker_threads";
import { expect, test } from "vitest";
test("worker", async () => {
  const worker = new Worker("require('node:worker_threads').parentPort.postMessage('ok')", { eval: true, env: ${FOREIGN} });
  const said = await new Promise((resolve) => worker.once("message", resolve));
  await worker.terminate();
  expect(said).toBe("ok");
});
`;

/** A child of the test, no test worker, starts the process under another recording. */
const INNER_TEST = `import { execFileSync } from "node:child_process";
import { test } from "vitest";
const inner = "require('node:child_process').execFileSync(process.execPath, ['-e', '0'], { env: ${FOREIGN.replaceAll('"', '\\"')} })";
test("inner", () => {
  execFileSync(process.execPath, ["-e", inner]);
});
`;

/** The Vitest CLI process, no test worker, starts the process under another recording. */
const SETUP = {
  "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"], globalSetup: ["./setup.ts"] } });\n`,
  "setup.ts": `import { execFileSync } from "node:child_process";\nexport default () => {\n  execFileSync(process.execPath, ["-e", "0"], { env: ${FOREIGN} });\n};\n`,
};

/** The Squeal CLI from source, for a test that runs `squeal ci record` itself. */
const CLI = join(resolve(import.meta.dirname, "../.."), "src/cli/index.ts");

/**
 * A test that runs a separate `squeal ci record` around `inner/`'s Vitest
 * run, whose test starts a process under yet another recording, and keeps
 * what that recording said in `inner.log`.
 */
const SEPARATE = {
  "outer.test.ts": `import { spawnSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { expect, test } from "vitest";
test("records inner", () => {
  const run = spawnSync(process.execPath, ["--import", "tsx", ${JSON.stringify(CLI)}, "ci", "record", "--out", "inner-parts", "--", process.execPath, ${JSON.stringify(VITEST)}, "run", "--root", "inner"], { encoding: "utf8" });
  writeFileSync("inner.log", run.stderr);
  expect(run.status, run.stderr).toBe(0);
}, 120_000);
`,
  "inner/package.json": JSON.stringify({ name: "inner", private: true, type: "module" }),
  "inner/vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"] } });\n`,
  "inner/b.test.ts": B_TEST,
};

/**
 * Review 0.1.805 B1: what a shell child sees, with an env of its own and
 * with the test's, plainly and recorded alike: no variable names this test
 * file. The test also starts a process under another recording, so a
 * record for it exists while the shells run.
 */
const SHELL_TEST = `import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { expect, test } from "vitest";
const FILE = join(import.meta.dirname, "s.test.ts");
const shell = (env) => execFileSync("sh", ["-c", 'printf "%s|" "\${SQUEAL_CI_TEST_FILE-unset}"; env'], { encoding: "utf8", ...(env ? { env } : {}) });
const KNOWN = ["SQUEAL_CI_GIVEN", "SQUEAL_CI_RECORD", "SQUEAL_OBSERVE", "SQUEAL_TEST_SETTLED_MS"];
test("shells see no test file", () => {
  execFileSync(process.execPath, ["-e", "0"], { env: ${FOREIGN} });
  // An inherited env also holds what the test's own env holds, as the CI job gave it.
  const cases = [[shell({ PATH: process.env.PATH }), KNOWN], [shell(), [...KNOWN, ...Object.keys(process.env)]]];
  for (const [seen, known] of cases) {
    expect(seen.startsWith("unset|")).toBe(true);
    const lines = seen.slice("unset|".length).split("\\n");
    // The recording's own variables, all there before row 018-110; SQUEAL_OBSERVE, the
    // daemon recorder's settings, names the test file since wave 12d, outside this row.
    const names = lines.map((line) => line.split("=")[0]).filter((name) => name.startsWith("SQUEAL_"));
    expect(names.filter((name) => !known.includes(name))).toEqual([]);
    // Review 0.1.805-r2 S5: this fixture's own path, absolute or as a whole relative value; a
    // caller's variable naming other files of that name (CI's SHARD_ARGS) is the caller's.
    const naming = lines.filter((line) => (line.includes(FILE) || line.endsWith("=s.test.ts")) && !line.startsWith("SQUEAL_OBSERVE="));
    expect(naming).toEqual([]);
  }
});
`;

/** A test file of odd name that starts a Vitest run of its own, below it, whose test starts B_TEST's child. */
const ODD = "ünï cöde.test.ts";
const NESTED = {
  [ODD]: `import { execFileSync } from "node:child_process";\nimport { test } from "vitest";\ntest("nested", () => {\n  execFileSync(process.execPath, [${JSON.stringify(VITEST)}, "run", "--root", "inner"], { stdio: "ignore" });\n});\n`,
  "inner/package.json": JSON.stringify({ name: "inner", private: true, type: "module" }),
  "inner/vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"] } });\n`,
  "inner/b.test.ts": B_TEST,
};

const STARTED =
  "started a process under another squeal ci record, which this recording cannot follow, so ci export can use no test file of this command";
const LINE = (who: string, run: string) =>
  `squeal ci record: ${who} ${STARTED}; run ${run} outside the recorded command\n`;
/** Review 0.1.805 S2: no test file is known, and none is assumed. */
const UNTIED = `squeal ci record: a process tied to no known test file (such as a setup step) ${STARTED}; move that process or setup step out of the recorded command\n`;
const EXPORT_LEFT = (n: string) =>
  `squeal ci export: no test file to export; left out: ${n} whose recorded command started a process its recording could not follow (see ci record's log for details); wrote nothing\n`;
const EXPORT_FILE = (name: string) =>
  `squeal ci export: left out ${name}: its recorded command started a process its recording could not follow\n`;

/**
 * Review 0.1.805-r2 B2: two test files in one process (Vitest's threads
 * pool), held in step by marker files, never by time. B starts a child
 * asynchronously; while that child lives, A starts its own child, sync or
 * async, and B's child then starts a process under another recording.
 * `both-sync`: A and B each wait in a sync spawn when B's child does.
 */
const THREADS = {
  "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"], pool: "threads", maxWorkers: 2 } });\n`,
};
/** A child's wait for marker `name` in the directory its first argument names; 30 s to deadlock. */
const UNTIL = `const fs = require("node:fs"); const dir = process.argv[1]; const until = (name) => { const end = Date.now() + 30000; while (!fs.existsSync(dir + "/" + name)) { if (Date.now() > end) throw new Error("no " + name); Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20); } };`;
/** B's child: once A's child runs, it starts a process under another recording. */
const B_CHILD = `${UNTIL} until("a.running"); require("node:child_process").execFileSync(process.execPath, ["-e", "0"], { env: ${FOREIGN} }); fs.writeFileSync(dir + "/b.done", "");`;
/** A's child: says it runs, and lives until B's child is done. */
const A_CHILD = `${UNTIL} fs.writeFileSync(dir + "/a.running", ""); until("b.done");`;
const TEST_HEAD = `import { execFileSync, spawn } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
const dir = import.meta.dirname;
const until = async (name) => {
  const end = Date.now() + 30000;
  while (!existsSync(join(dir, name))) {
    if (Date.now() > end) throw new Error("no " + name);
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
};
const exited = (child) => new Promise((resolve) => child.on("exit", resolve));
`;

/** `a.test.ts` and `b.test.ts` for one interleaving: how A and B start their children. */
function threadFiles(a: "sync" | "async", b: "sync" | "async"): Record<string, string> {
  const start = (code: string, how: "sync" | "async") =>
    how === "sync"
      ? `execFileSync(process.execPath, ["-e", ${JSON.stringify(code)}, dir]);`
      : `expect(await exited(spawn(process.execPath, ["-e", ${JSON.stringify(code)}, dir], { stdio: "inherit" }))).toBe(0);`;
  // B's async child is started, and its record written, before A goes on.
  const bAsync = `const child = spawn(process.execPath, ["-e", ${JSON.stringify(B_CHILD)}, dir], { stdio: "inherit" });
  writeFileSync(join(dir, "b.spawned"), "");
  expect(await exited(child)).toBe(0);`;
  return {
    ...THREADS,
    "a.test.ts": `${TEST_HEAD}test("a", async () => {\n  ${b === "async" ? 'await until("b.spawned");\n  ' : ""}${start(A_CHILD, a)}\n}, 60_000);\n`,
    "b.test.ts": `${TEST_HEAD}test("b", async () => {\n  ${b === "async" ? bAsync : start(B_CHILD, "sync")}\n}, 60_000);\n`,
  };
}

/** `files` recorded under `ci record`, as CI does: what it said, and the parts directory. */
async function recorded(name: string, files: Record<string, string>, env: NodeJS.ProcessEnv = {}) {
  const dir = scratch(name);
  const root = committed(dir, { ...FILES, ...files });
  const out = join(dir, "parts");
  const { code, said } = await recordVitest(root, out, [], env);
  expect(code, said).toBe(0);
  return { root, out, said };
}

/** `squeal ci export` of `out` in a fresh clone of `root`. */
async function exported(root: string, out: string) {
  const clone = cloneOf(root, "job");
  return ci(["export", "--parts", out, "--out", join(clone, "results.json.gz")], clone);
}

describe("ci record and ci export name a part withheld whole (row 018-110)", () => {
  it("says nothing new for a part not withheld, which exports", SLOW, async () => {
    const { root, out, said } = await recorded("withheld-none", {});
    expect(said).not.toContain("cannot follow");
    expect(said).toMatch(/^squeal ci record: wrote 1 part with 1 test file to /m);
    const { code, said: exportSaid } = await exported(root, out);
    expect(code, exportSaid).toBe(0);
    expect(exportSaid).toContain("Exported 1 test file, 2 results, to ");
    expect(exportSaid).not.toContain("could not follow");
  });

  it(
    "names b.test.ts, whose child names another recording, and the export gives the reason for both files",
    SLOW,
    async () => {
      // Review 0.1.805 S1: a value the CI job's env holds is no record of this recording.
      const stale = { SQUEAL_CI_TEST_FILE: "old.test.ts" };
      const { root, out, said } = await recorded("withheld-child", { "b.test.ts": B_TEST }, stale);
      expect(said).toContain(LINE("b.test.ts", "b.test.ts"));
      expect(said).not.toContain("old.test.ts");
      expect(said.match(/cannot follow/g)).toHaveLength(1);
      const { code, said: exportSaid } = await exported(root, out);
      expect(code).toBe(1);
      expect(exportSaid).toContain(EXPORT_LEFT("2 test files"));
      expect(exportSaid).toContain(EXPORT_FILE("a.test.ts"));
      expect(exportSaid).toContain(EXPORT_FILE("b.test.ts"));
      expect(exportSaid).not.toContain("not what their shard read");
      expect(exportSaid).not.toContain("recorded other content, or none");
    },
  );

  it("names the test file whose Worker's env names another recording", SLOW, async () => {
    const { said } = await recorded("withheld-worker", { "w.test.ts": WORKER_TEST });
    expect(said).toContain(LINE("w.test.ts", "w.test.ts"));
  });

  it("names the test file whose child's child names another recording", SLOW, async () => {
    const { said } = await recorded("withheld-inner", { "i.test.ts": INNER_TEST });
    expect(said).toContain(LINE("i.test.ts", "i.test.ts"));
  });

  it(
    "names the outermost test file, of any name, through a Vitest run a test starts",
    SLOW,
    async () => {
      const { said } = await recorded("withheld-nested", NESTED);
      expect(said).toContain(LINE(ODD, ODD));
    },
  );

  it(
    "names the outer and the inner test file of a separate ci record a test starts",
    SLOW,
    async () => {
      const { root, said } = await recorded("withheld-separate", SEPARATE);
      expect(said).toContain(LINE("outer.test.ts", "outer.test.ts"));
      expect(said).not.toContain("inner/b.test.ts");
      const inner = readFileSync(join(root, "inner.log"), "utf8");
      expect(inner).toContain(LINE("inner/b.test.ts", "inner/b.test.ts"));
      expect(inner).not.toContain("outer.test.ts");
    },
  );

  it(
    "puts no test file in a shell's env, own or inherited, plainly or recorded",
    SLOW,
    async () => {
      // Review 0.1.805-r2 S5: the caller's env names other files of that name, as CI's does.
      const caller = {
        SHARD_ARGS: "--pin test/keys/validity/adapters.test.ts:1 --pin s.test.ts:1",
      };
      const { root, said } = await recorded("withheld-shell", { "s.test.ts": SHELL_TEST }, caller);
      expect(said).toContain(LINE("s.test.ts", "s.test.ts"));
      const plain = spawnSync(process.execPath, [VITEST, "run", "s.test.ts"], {
        cwd: root,
        encoding: "utf8",
        env: { ...process.env, ...caller },
      });
      expect(plain.status, `${plain.stdout}${plain.stderr}`).toBe(0);
    },
  );

  it("escapes control characters in a test file's name, on one line", SLOW, async () => {
    const name = "n\nr\re\u001b[31m.test.ts";
    const { said } = await recorded("withheld-control", { [name]: B_TEST });
    const shown = '"n\\nr\\re\\u001b[31m.test.ts"';
    expect(said).toContain(LINE(shown, shown));
    expect(said).not.toContain("\u001b");
  });

  it("ties a setup step's process to no test, and the export claims none", SLOW, async () => {
    const { root, out, said } = await recorded("withheld-setup", SETUP);
    expect(said).toContain(UNTIED);
    const { code, said: exportSaid } = await exported(root, out);
    expect(code).toBe(1);
    expect(exportSaid).toContain(EXPORT_LEFT("1 test file"));
    expect(exportSaid).toContain(EXPORT_FILE("a.test.ts"));
    expect(exportSaid).not.toMatch(/a test (there )?started/);
  });
});

describe("two test files in one process (review 0.1.805-r2 B2)", () => {
  it("names B, whose async child withholds, while A waits in a sync spawn", SLOW, async () => {
    const { said } = await recorded("withheld-threads-sync", threadFiles("sync", "async"));
    expect(said).toContain(LINE("b.test.ts", "b.test.ts"));
    expect(said).not.toContain("a.test.ts");
  });

  it("names B when A's child starts asynchronously (control)", SLOW, async () => {
    const { said } = await recorded("withheld-threads-async", threadFiles("async", "async"));
    expect(said).toContain(LINE("b.test.ts", "b.test.ts"));
    expect(said).not.toContain("a.test.ts");
  });

  it("names no test file when A and B both wait in sync spawns", SLOW, async () => {
    const { said } = await recorded("withheld-threads-both-sync", threadFiles("sync", "sync"));
    expect(said).toContain(UNTIED);
    expect(said).not.toContain("a.test.ts");
    expect(said).not.toContain("b.test.ts");
  });
});

describe("node:test: a test file whose child names another recording (row 018-110)", () => {
  it("names that file", SLOW, async () => {
    const root = project({
      "squeal.config.json": '{"nodeTest":[{"name":"u","include":["test/*.test.mjs"]}]}\n',
      "test/a.test.mjs": `import { test } from "node:test";\ntest("a", () => {});\n`,
      "test/b.test.mjs": `import { execFileSync } from "node:child_process";\nimport { test } from "node:test";\ntest("b", () => {\n  execFileSync(process.execPath, ["-e", "0"], { env: ${FOREIGN} });\n});\n`,
    });
    const command = [
      process.execPath,
      "--test",
      "--test-reporter=spec",
      "--test-reporter-destination=stdout",
      ...reporterPair(),
      "test/a.test.mjs",
      "test/b.test.mjs",
    ];
    const { code, stderr, parts } = await record(root, command, { ...process.env, CI: "true" });
    expect(code, stderr).toBe(0);
    expect(parts.some((part) => part.touched === "all")).toBe(true);
    expect(stderr).toContain(LINE("test/b.test.mjs", "test/b.test.mjs"));
  });
});
