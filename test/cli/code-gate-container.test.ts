import {
  accessSync,
  constants,
  existsSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { runGateFiles } from "../../src/cli/code-gate-files.js";
import { ADAPTERS } from "../../src/cli/code-gate-runners.js";
import type { GateReport } from "../../src/core/code/gate/report.js";
import type { GateAdapters } from "../../src/core/code/gate/runners.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { FixtureRepo } from "../daemon/helpers.js";
import { git } from "../hash/git-repo.js";
import { edit, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import { hasRecord, keepPolicy, keysNow, runIdsAt } from "./code-gate-keep-kit.js";
import { DOUBLED, NODE_BASE, runMoments } from "./code-gate-moments-kit.js";

/*
 * Spec 020 D20 and 027 D4/D7 (row 020-75): a `nodeTest` entry that names a
 * container target never runs on this machine under `squeal code --base` or
 * `runGateFiles`, reads and writes no stored result, runs no `prepare`, and
 * its functions read `incomplete` (`in-container`).
 */

const CONTAINER_POLICY = {
  nodeTest: [{ name: "unit", include: ["test/*.test.mjs"], container: "backend" }],
  containers: { backend: { image: "example:latest" } },
};

const CONTAINER_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify(CONTAINER_POLICY)}\n`,
};

const CONTAINER_KEEP_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": keepPolicy("lookup-only", CONTAINER_POLICY),
};

const MATH_TEST: TestFileRef = { project: "unit", path: "test/math.test.mjs" };
const HOST_TEST: TestFileRef = { project: "host", path: "test/host.test.mjs" };
const HOLD_LINE =
  'stderr: squeal code: node:test project "unit" runs in container target "backend": the gate does not run its 1 selected test file on this machine';

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function featureBranch(
  baseFiles: Readonly<Record<string, string>>,
  branchFiles: Readonly<Record<string, string>> = { "src/math.mjs": DOUBLED },
): string {
  const root = repo(baseFiles);
  git(root, ["checkout", "-q", "-b", "feature"]);
  edit(root, branchFiles);
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "feature"]);
  return root;
}

function fixtureView(root: string, env: NodeJS.ProcessEnv = {}): FixtureRepo {
  const realRoot = realpathSync(root);
  return {
    root: realRoot,
    commonDir: realpathSync(join(realRoot, ".git")),
    worktreeId: worktreeIdFor(realRoot),
    runtimeDir: "",
    socketPath: "",
    env,
    cleanup: () => {},
  };
}

function findExecutable(name: string): string {
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (dir === "") continue;
    const candidate = join(dir, name);
    try {
      accessSync(candidate, constants.X_OK);
      return candidate;
    } catch {
      // Not executable in this PATH entry.
    }
  }
  throw new Error(`could not locate ${name} on PATH`);
}

function isolatedDockerlessEnv(): NodeJS.ProcessEnv {
  const emptyConfig = mkdtempSync(join(tmpdir(), "squeal-gate-noconsent-"));
  const temp = mkdtempSync(join(tmpdir(), "squeal-gate-tmp-"));
  const bin = mkdtempSync(join(tmpdir(), "squeal-gate-nodocker-"));
  symlinkSync(findExecutable("git"), join(bin, "git"));
  symlinkSync(process.execPath, join(bin, "node"));
  const saved = {
    HOME: process.env.HOME,
    XDG_CONFIG_HOME: process.env.XDG_CONFIG_HOME,
    TMPDIR: process.env.TMPDIR,
    PATH: process.env.PATH,
  };
  process.env.HOME = emptyConfig;
  process.env.XDG_CONFIG_HOME = emptyConfig;
  process.env.TMPDIR = temp;
  process.env.PATH = bin;
  cleanups.push(() => {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    rmSync(emptyConfig, { recursive: true, force: true });
    rmSync(temp, { recursive: true, force: true });
    rmSync(bin, { recursive: true, force: true });
  });
  return { HOME: emptyConfig, XDG_CONFIG_HOME: emptyConfig, TMPDIR: temp, PATH: bin };
}

/** Wraps `ADAPTERS.nodeTest` so opening emits one note, pinning hold-line order after adapter notes. */
function notingAdapters(noteText: string): GateAdapters {
  return {
    vitest: ADAPTERS.vitest,
    nodeTest: async (project, opts) => {
      opts.note(noteText);
      return ADAPTERS.nodeTest(project, opts);
    },
  };
}

describe("squeal code --base with a container node:test entry (row 020-75)", () => {
  it(
    "holds out a container entry: no run, line after adapter note and before selection, incomplete (in-container), exit 3",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(CONTAINER_BASE);

      const ran = await runMoments(root, ["--base", "main", "--json"], {
        adapters: notingAdapters("adapter open note"),
      });

      expect(ran.code).toBe(3);
      expect(ran.log).toContain("open node:test:unit");
      expect(ran.log.filter((l) => l.startsWith("run "))).toEqual([]);
      const noteAt = ran.log.indexOf("stderr: squeal code: adapter open note");
      const holdAt = ran.log.indexOf(HOLD_LINE);
      const selectAt = ran.log.findIndex((l) => l.startsWith("stderr: squeal code: node:test: "));
      expect(noteAt).toBeGreaterThan(-1);
      expect(holdAt).toBeGreaterThan(noteAt);
      expect(selectAt).toBeGreaterThan(holdAt);

      const report = JSON.parse(ran.stdout) as GateReport;
      expect(report.verdict).toBe("incomplete");
      expect(report.functions.find((f) => f.qualifiedName === "double")).toMatchObject({
        state: "incomplete",
        gap: "in-container",
      });
      const [nodeRun] = report.runs;
      expect(nodeRun?.runner).toBe("node-test");
      expect(nodeRun?.selected).toEqual(["test/math.test.mjs"]);
      expect(nodeRun?.completed).toEqual([]);
      expect(nodeRun?.notFinished).toEqual([]);
      expect(nodeRun?.prepare).toBeUndefined();
      expect(nodeRun?.inContainer).toEqual([
        { project: "unit", target: "backend", notRun: ["test/math.test.mjs"] },
      ]);

      const text = await runMoments(root, ["--base", "main"]);
      expect(text.code).toBe(3);
      expect(text.stdout).toContain(
        "a test file that loads it runs in a container target, which the gate does not run",
      );
    },
  );

  it(
    "with coverage on: nothing is kept at the host's key, and a second run still runs nothing",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(CONTAINER_KEEP_BASE);
      const view = fixtureView(root);

      const first = await runMoments(root, ["--base", "main", "--json"]);
      expect(first.code).toBe(3);
      expect(first.log.filter((l) => l.startsWith("run "))).toEqual([]);
      const [key] = await keysNow(view, [MATH_TEST]);
      expect(hasRecord(view, key as CheckKey)).toBe(false);
      expect(runIdsAt(view, key as CheckKey)).toEqual([]);

      const second = await runMoments(root, ["--base", "main", "--json"]);
      expect(second.code).toBe(3);
      expect(second.log.filter((l) => l.startsWith("run "))).toEqual([]);
      expect(hasRecord(view, key as CheckKey)).toBe(false);
      expect(runIdsAt(view, key as CheckKey)).toEqual([]);
    },
  );

  it("holds out with no consent file and no docker on PATH", SLOW, async () => {
    const root = featureBranch(CONTAINER_BASE);
    const env = isolatedDockerlessEnv();

    expect(readdirSync(env.HOME as string)).toEqual([]);
    expect(existsSync(join(env.PATH as string, "docker"))).toBe(false);

    const ran = await runMoments(root, ["--base", "main", "--json"], { env });
    expect(ran.code).toBe(3);
    expect(ran.log).toContain("open node:test:unit");
    expect(ran.log.filter((l) => l.startsWith("run "))).toEqual([]);
    const report = JSON.parse(ran.stdout) as GateReport;
    expect(report.verdict).toBe("incomplete");
    expect(report.functions.find((f) => f.qualifiedName === "double")?.gap).toBe("in-container");
  });

  it(
    "with ioReads: true, io.* reads equal a host entry's, and worktree policy is read once",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const hostRoot = featureBranch(NODE_BASE);
      const containerRoot = featureBranch({
        ...CONTAINER_BASE,
        "squeal.config.json": `${JSON.stringify({ ...CONTAINER_POLICY, complexity: { threshold: -1 } })}\n`,
      });

      const host = await runMoments(hostRoot, ["--base", "main", "--json"], { ioReads: true });
      const held = await runMoments(containerRoot, ["--base", "main", "--json"], { ioReads: true });

      expect(held.code).toBe(3);
      expect(held.log.filter((l) => l.startsWith("io."))).toEqual(
        host.log.filter((l) => l.startsWith("io.")),
      );
      const policyReads = held.log.filter(
        (l) =>
          l ===
          'stderr: squeal code: squeal.config.json: "complexity.threshold" must be a positive integer, got -1',
      );
      expect(policyReads).toHaveLength(1);
    },
  );

  it(
    "reads container from head only: head-only holds out, base-only runs on this machine",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const headOnly = featureBranch(NODE_BASE, {
        "squeal.config.json": CONTAINER_BASE["squeal.config.json"] as string,
        "src/math.mjs": DOUBLED,
      });
      const held = await runMoments(headOnly, ["--base", "main", "--json"]);
      expect(held.code).toBe(3);
      expect(held.log.filter((l) => l.startsWith("run "))).toEqual([]);
      expect((JSON.parse(held.stdout) as GateReport).functions[0]?.gap).toBe("in-container");

      const baseOnly = featureBranch(CONTAINER_BASE, {
        "squeal.config.json": NODE_BASE["squeal.config.json"] as string,
        "src/math.mjs": DOUBLED,
      });
      const ran = await runMoments(baseOnly, ["--base", "main", "--json"]);
      expect(ran.code).toBe(0);
      expect(ran.log).toContain("run test/math.test.mjs");
      expect((JSON.parse(ran.stdout) as GateReport).verdict).toBe("pass");
    },
  );

  it("an entry with both prepare and container runs no prepare command", SLOW, async () => {
    ownHomeAndTmp();
    const policy = {
      nodeTest: [
        {
          name: "unit",
          include: ["test/*.test.mjs"],
          container: "backend",
          prepare: {
            command: [
              process.execPath,
              "-e",
              "require('node:fs').writeFileSync('prepared.marker','ran'); console.log('prepared-ok')",
            ],
          },
        },
      ],
      containers: { backend: { image: "example:latest" } },
    };
    const root = featureBranch({
      ...NODE_BASE,
      "squeal.config.json": `${JSON.stringify(policy)}\n`,
    });

    const ran = await runMoments(root, ["--base", "main", "--json"]);
    expect(ran.code).toBe(3);
    expect(ran.stderr).not.toContain("prepared-ok");
    expect(existsSync(join(root, "prepared.marker"))).toBe(false);
    const report = JSON.parse(ran.stdout) as GateReport;
    expect(report.runs[0]?.prepare).toBeUndefined();
    expect(report.runs[0]?.inContainer).toEqual([
      { project: "unit", target: "backend", notRun: ["test/math.test.mjs"] },
    ]);
    expect(report.functions[0]?.gap).toBe("in-container");
  });

  it(
    "--test, --rerun-stored-failures, and --narrow never run a container entry's file",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(CONTAINER_KEEP_BASE);

      for (const args of [
        ["--base", "main", "--test", "test/math.test.mjs", "--json"],
        ["--base", "main", "--rerun-stored-failures", "--json"],
        ["--base", "main", "--narrow", "--json"],
      ]) {
        const ran = await runMoments(root, args);
        expect(ran.code, args.join(" ")).toBe(3);
        expect(
          ran.log.filter((l) => l.startsWith("run ")),
          args.join(" "),
        ).toEqual([]);
      }
    },
  );

  it(
    "a container entry's file that the scope leaves out is left out like any other (D14): no hold, and a passing host loader passes",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const base: Readonly<Record<string, string>> = {
        ...NODE_BASE,
        "squeal.config.json": `${JSON.stringify({
          nodeTest: [
            { name: "unit", include: ["test/math.test.mjs"], container: "backend" },
            { name: "host", include: ["test/host.test.mjs"] },
          ],
          containers: { backend: { image: "example:latest" } },
          checks: [
            { name: "in-image", at: "manual", runner: "nodeTest", tests: ["test/math.test.mjs"] },
          ],
        })}\n`,
        "test/host.test.mjs":
          'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { double } from "../src/math.mjs";\n\ntest("doubles on the host", () => assert.equal(double(3), 6));\n',
      };
      const root = featureBranch(base);

      const ran = await runMoments(root, ["--base", "main", "--json"]);

      expect(ran.code).toBe(0);
      expect(ran.log.filter((l) => l.startsWith("run "))).toEqual(["run test/host.test.mjs"]);
      expect(ran.stderr).not.toContain("runs in container target");
      const report = JSON.parse(ran.stdout) as GateReport;
      const double = report.functions.find((f) => f.qualifiedName === "double");
      expect(double).toMatchObject({ state: "pass", gap: null });
      expect(double?.loaders.leftOut).toEqual(["test/math.test.mjs"]);
      expect(report.runs[0]?.inContainer).toBeUndefined();

      // Named for one run, the scope runs it, so it is held and the function cannot pass.
      const named = await runMoments(root, ["--base", "main", "--group", "in-image", "--json"]);
      expect(named.code).toBe(3);
      // The host file is read from the stores now (the first run kept it); the held file never runs.
      expect(named.log.filter((l) => l.startsWith("run "))).toEqual([]);
      expect(named.stderr).toContain(
        'node:test project "unit" runs in container target "backend": the gate does not run its 1 selected test file on this machine',
      );
      const again = JSON.parse(named.stdout) as GateReport;
      expect(again.functions.find((f) => f.qualifiedName === "double")).toMatchObject({
        state: "incomplete",
        gap: "in-container",
      });
    },
  );

  it("a host entry beside a container entry runs and keeps as before", SLOW, async () => {
    ownHomeAndTmp();
    const mixedPolicy = keepPolicy("lookup-only", {
      nodeTest: [
        { name: "unit", include: ["test/math.test.mjs"], container: "backend" },
        { name: "host", include: ["test/host.test.mjs"] },
      ],
      containers: { backend: { image: "example:latest" } },
    });
    const base: Readonly<Record<string, string>> = {
      ...NODE_BASE,
      "squeal.config.json": mixedPolicy,
      "src/host.mjs": "export function triple(x) {\n  return x * 3;\n}\n",
      "test/host.test.mjs":
        'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { triple } from "../src/host.mjs";\n\ntest("triples", () => assert.equal(triple(2), 6));\n',
    };
    const root = featureBranch(base, {
      "src/math.mjs": DOUBLED,
      "src/host.mjs": "export function triple(x) {\n  return x + x + x;\n}\n",
    });
    const view = fixtureView(root);

    const ran = await runMoments(root, ["--base", "main", "--json"]);
    expect(ran.code).toBe(3);
    expect(ran.log).toContain("open node:test:unit");
    expect(ran.log).toContain("open node:test:host");
    expect(ran.log.filter((l) => l.startsWith("run "))).toEqual(["run test/host.test.mjs"]);
    const report = JSON.parse(ran.stdout) as GateReport;
    expect(report.functions.find((f) => f.qualifiedName === "triple")).toMatchObject({
      state: "pass",
      gap: null,
    });
    expect(report.functions.find((f) => f.qualifiedName === "double")).toMatchObject({
      state: "incomplete",
      gap: "in-container",
    });
    expect(report.runs[0]?.completed).toEqual(["test/host.test.mjs"]);
    expect(report.runs[0]?.inContainer).toEqual([
      { project: "unit", target: "backend", notRun: ["test/math.test.mjs"] },
    ]);

    const [heldKey, hostKey] = await keysNow(view, [MATH_TEST, HOST_TEST]);
    expect(hasRecord(view, hostKey as CheckKey)).toBe(true);
    expect(runIdsAt(view, hostKey as CheckKey)).toHaveLength(1);
    expect(hasRecord(view, heldKey as CheckKey)).toBe(false);
    expect(runIdsAt(view, heldKey as CheckKey)).toEqual([]);
  });

  it(
    "files-only run (runGateFiles) answers outcome not-run with reason container and keeps nothing",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = featureBranch(CONTAINER_KEEP_BASE);
      const view = fixtureView(root);

      const result = await runGateFiles({
        root: root as AbsolutePath,
        files: ["test/math.test.mjs"],
        budgetSeconds: 120,
        store: true,
      });

      expect(result.runs).toEqual([
        {
          runner: "node-test",
          path: "test/math.test.mjs",
          outcome: "not-run",
          from: "run",
          failed: [],
          skipped: false,
          reason: "container",
        },
      ]);
      expect(result.kept).toEqual([]);
      const [key] = await keysNow(view, [MATH_TEST]);
      expect(hasRecord(view, key as CheckKey)).toBe(false);
      expect(runIdsAt(view, key as CheckKey)).toEqual([]);
    },
  );
});
