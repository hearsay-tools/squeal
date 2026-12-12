import { join } from "node:path";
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
 * `b.test.ts`, whose child names another recording. A test worker's
 * children carry its test file, so a process below the test names it too,
 * the outermost through a nested run.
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

/** A test file of odd name that starts a Vitest run of its own, below it, whose test starts B_TEST's child. */
const ODD = "ünï cöde.test.ts";
const NESTED = {
  [ODD]: `import { execFileSync } from "node:child_process";\nimport { test } from "vitest";\ntest("nested", () => {\n  execFileSync(process.execPath, [${JSON.stringify(VITEST)}, "run", "--root", "inner"], { stdio: "ignore" });\n});\n`,
  "inner/package.json": JSON.stringify({ name: "inner", private: true, type: "module" }),
  "inner/vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["*.test.ts"] } });\n`,
  "inner/b.test.ts": B_TEST,
};

const LINE = (who: string, run: string) =>
  `squeal ci record: ${who} started a process under another squeal ci record, which this recording cannot follow, so ci export can use no test file of this command; run ${run} outside the recorded command\n`;

/** `files` recorded under `ci record`, as CI does: what it said, and the parts directory. */
async function recorded(name: string, files: Record<string, string>) {
  const dir = scratch(name);
  const root = committed(dir, { ...FILES, ...files });
  const out = join(dir, "parts");
  const { code, said } = await recordVitest(root, out);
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
    expect(exportSaid).not.toContain("withheld all its evidence");
  });

  it(
    "names b.test.ts, whose child names another recording, and the export gives the reason for both files",
    SLOW,
    async () => {
      const { root, out, said } = await recorded("withheld-child", { "b.test.ts": B_TEST });
      expect(said).toContain(LINE("b.test.ts", "b.test.ts"));
      expect(said.match(/cannot follow/g)).toHaveLength(1);
      const { code, said: exportSaid } = await exported(root, out);
      expect(code).toBe(1);
      expect(exportSaid).toContain(
        "squeal ci export: no test file to export; left out: 2 test files whose shard withheld all its evidence (a test there started a process its recording could not follow; ci record's log names it); wrote nothing\n",
      );
      expect(exportSaid).toContain(
        "squeal ci export: left out a.test.ts: its shard withheld all its evidence\n",
      );
      expect(exportSaid).toContain(
        "squeal ci export: left out b.test.ts: its shard withheld all its evidence\n",
      );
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

  it("says the test file is unknown when no test worker starts it", SLOW, async () => {
    const { said } = await recorded("withheld-setup", SETUP);
    expect(said).toContain(LINE("a process of no known test file", "the test that starts it"));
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
